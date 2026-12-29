//! VPS configuration backup and restore.
//!
//! A backup is a gzipped tar of the server state needed to reproduce a
//! deployment on another VPS:
//!   opt/easynet/.env
//!   var/lib/easynet/ (excluding deploy rollback backups)
//!   etc/ssl/easynet-edge/
//!   root/.acme.sh/
//!   usr/local/etc/xray/
//!   etc/hysteria/
//!   etc/shadowsocks-rust/
//!   etc/amnezia/amneziawg/
//! Archives are stored locally under `<state>/backups/<server>/` (mode 600)
//! encrypted with XChaCha20-Poly1305 since v2, with a JSON manifest. Restore validates every archive entry,
//! uploads the local scripts bundle, extracts the backup, runs the server-side
//! deploy, and leaves profile fetching to the caller.

use std::fmt;
use std::fs::{self, DirBuilder, OpenOptions};
use std::io::{Read, Write};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use base64::{Engine, engine::general_purpose::STANDARD};
use chacha20poly1305::{
    XChaCha20Poly1305, XNonce,
    aead::{Aead, KeyInit, Payload},
};
use flate2::read::GzDecoder;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tar::Archive;

use crate::deploy;
use crate::remote::{self, Client};
use crate::state::{self, Dirs};

const MAX_ARCHIVE_BYTES: u64 = 64 * 1024 * 1024;
const MAX_EXTRACTED_BYTES: u64 = 256 * 1024 * 1024;

#[derive(Debug)]
pub struct BackupError(pub String);

impl fmt::Display for BackupError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for BackupError {}

impl From<state::StateError> for BackupError {
    fn from(error: state::StateError) -> Self {
        Self(error.to_string())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct BackupManifest {
    pub version: u32,
    pub server: String,
    pub host: String,
    pub created_unix: u64,
    pub archive: String,
    pub sha256: String,
    pub size: u64,
    pub env_keys: Vec<String>,
}

fn err(e: impl fmt::Display) -> BackupError {
    BackupError(e.to_string())
}

fn random<const N: usize>() -> Result<[u8; N], BackupError> {
    let mut bytes = [0; N];
    getrandom::getrandom(&mut bytes).map_err(err)?;
    Ok(bytes)
}

fn key_path(dirs: &Dirs, server: &str) -> Result<PathBuf, BackupError> {
    backups_root(dirs, server)?;
    Ok(dirs.root.join("recovery").join(format!("{server}.key")))
}

fn recovery_key(dirs: &Dirs, server: &str, create: bool) -> Result<[u8; 32], BackupError> {
    let path = key_path(dirs, server)?;
    let _lock = state::lock_exclusive(&path.with_extension("lock"))?;
    if !path.try_exists().map_err(err)? {
        if !create
            || backup_list(dirs, server)?
                .iter()
                .any(|(_, m)| m.version == 2)
        {
            return Err(err(
                "missing recovery key; import it with backup import-key",
            ));
        }
        state::write_secret(&path, &random::<32>()?)?;
    }
    state::read_secret(&path)?
        .try_into()
        .map_err(|_| err("invalid recovery key"))
}

pub fn export_key(dirs: &Dirs, server: &str, target: &Path) -> Result<(), BackupError> {
    let key = recovery_key(dirs, server, false)?;
    let mut out = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(target)
        .map_err(err)?;
    out.write_all(&key)
        .and_then(|_| out.sync_all())
        .map_err(err)
}

pub fn import_key(dirs: &Dirs, server: &str, source: &Path) -> Result<(), BackupError> {
    let path = key_path(dirs, server)?;
    let _lock = state::lock_exclusive(&path.with_extension("lock"))?;
    if path.try_exists().map_err(err)? {
        return Err(err("refusing to replace existing recovery key"));
    }
    let mut bytes = Vec::new();
    fs::File::open(source)
        .map_err(err)?
        .take(33)
        .read_to_end(&mut bytes)
        .map_err(err)?;
    let key: [u8; 32] = bytes
        .try_into()
        .map_err(|_| err("expected a 32-byte recovery key"))?;
    let (_, m) = backup_list(dirs, server)?
        .into_iter()
        .rev()
        .find(|(_, m)| m.version == 2)
        .ok_or_else(|| err("copy encrypted archive and manifest before importing key"))?;
    verified_data(
        dirs,
        server,
        &backups_root(dirs, server)?.join(m.archive),
        Some(&key),
    )?;
    state::write_secret(&path, &key)?;
    Ok(())
}

// Bound the mobile JSON bridge's peak memory use. CLI files keep their larger limit.
const PORTABLE_LIMIT: usize = 8 * 1024 * 1024;

#[derive(Serialize, Deserialize)]
struct Portable {
    manifest: BackupManifest,
    ciphertext: String,
}

pub fn portable_export(
    dirs: &Dirs,
    id: &str,
    archive: &str,
    key_only: bool,
) -> Result<String, BackupError> {
    if !valid_backup_name(archive) || !archive.ends_with(".enb") {
        return Err(err("encrypted backup required"));
    }
    let path = backups_root(dirs, id)?.join(archive);
    if fs::symlink_metadata(&path).map_err(err)?.len() > PORTABLE_LIMIT as u64 {
        return Err(err("backup exceeds 8 MiB; use CLI"));
    }
    let manifest = verify_backup_for(dirs, id, &path)?;
    if key_only {
        return Ok(STANDARD.encode(recovery_key(dirs, id, false)?));
    }
    let mut bytes = Vec::new();
    OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(path)
        .map_err(err)?
        .take(PORTABLE_LIMIT as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(err)?;
    if format!("{:x}", Sha256::digest(&bytes)) != manifest.sha256 {
        return Err(err("backup changed"));
    }
    serde_json::to_string(&Portable {
        manifest,
        ciphertext: STANDARD.encode(bytes),
    })
    .map_err(err)
}

pub fn portable_import(
    dirs: &Dirs,
    document: &str,
    encoded_key: &str,
) -> Result<BackupManifest, BackupError> {
    if document.len() > 12 * 1024 * 1024 || encoded_key.len() > 128 {
        return Err(err("file too large"));
    }
    let Portable {
        manifest: m,
        ciphertext,
    } = serde_json::from_str(document).map_err(|_| err("invalid backup file"))?;
    let dir = backups_root(dirs, &m.server)?;
    let key_path = key_path(dirs, &m.server)?;
    let key: [u8; 32] = STANDARD
        .decode(encoded_key.trim())
        .map_err(|_| err("invalid recovery key"))?
        .try_into()
        .map_err(|_| err("invalid recovery key"))?;
    let bytes = STANDARD
        .decode(ciphertext)
        .map_err(|_| err("invalid encrypted backup"))?;
    let stem = archive_stem(&m.archive, m.version).ok_or_else(|| err("invalid backup name"))?;
    if m.version != 2
        || m.created_unix > 253402300799
        || serde_json::to_vec(&m).map_err(err)?.len() > 1024 * 1024
        || !valid_backup_name(&m.archive)
        || bytes.len() > PORTABLE_LIMIT
        || bytes.len() as u64 != m.size
        || format!("{:x}", Sha256::digest(&bytes)) != m.sha256
    {
        return Err(err("invalid encrypted backup"));
    }
    validate_stream(unseal(&key, &m, &bytes)?.as_slice())?;
    let _lock = state::lock_exclusive(&key_path.with_extension("lock"))?;
    let archive = dir.join(&m.archive);
    let manifest = dir.join(format!("{stem}.json"));
    if key_path.try_exists().map_err(err)? {
        if state::read_secret(&key_path)? != key {
            return Err(err("conflicting local recovery key"));
        }
    } else {
        if let Some((_, old)) = backup_list(dirs, &m.server)?
            .into_iter()
            .find(|(_, b)| b.version == 2)
        {
            verified_data(dirs, &m.server, &dir.join(old.archive), Some(&key))?;
        }
        state::write_secret(&key_path, &key)?;
    }
    if archive.try_exists().map_err(err)? || manifest.try_exists().map_err(err)? {
        if verified_data(dirs, &m.server, &archive, Some(&key))?.0 == m {
            return Ok(m);
        }
        return Err(err("backup already exists"));
    }
    state::write_private(&archive, &bytes)?;
    if let Err(e) = state::write_private(&manifest, &serde_json::to_vec(&m).map_err(err)?) {
        let _ = fs::remove_file(archive);
        return Err(e.into());
    }
    Ok(m)
}

fn aad(m: &BackupManifest) -> Result<Vec<u8>, BackupError> {
    serde_json::to_vec(&(
        m.version,
        &m.server,
        &m.host,
        m.created_unix,
        &m.archive,
        &m.env_keys,
    ))
    .map_err(err)
}

fn seal(key: &[u8; 32], m: &BackupManifest, data: &[u8]) -> Result<Vec<u8>, BackupError> {
    let nonce = random::<24>()?;
    let mut out = nonce.to_vec();
    let n: &XNonce = (&nonce).into();
    out.extend(
        XChaCha20Poly1305::new(key.into())
            .encrypt(
                n,
                Payload {
                    msg: data,
                    aad: &aad(m)?,
                },
            )
            .map_err(|_| err("backup encryption failed"))?,
    );
    Ok(out)
}

fn unseal(key: &[u8; 32], m: &BackupManifest, data: &[u8]) -> Result<Vec<u8>, BackupError> {
    let (nonce, msg) = data
        .split_at_checked(24)
        .ok_or_else(|| err("truncated backup"))?;
    let nonce: &[u8; 24] = nonce.try_into().map_err(err)?;
    XChaCha20Poly1305::new(key.into())
        .decrypt(nonce.into(), Payload { msg, aad: &aad(m)? })
        .map_err(|_| err("backup authentication failed; check recovery key and archive"))
}

fn archive_stem(name: &str, version: u32) -> Option<&str> {
    match version {
        1 => name.strip_suffix(".tar.gz"),
        2 => name.strip_suffix(".enb"),
        _ => None,
    }
}

struct LimitedWriter<W: Write> {
    inner: W,
    size: u64,
}

impl<W: Write> Write for LimitedWriter<W> {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        let next = self.size.saturating_add(buf.len() as u64);
        if next > MAX_ARCHIVE_BYTES {
            return Err(std::io::Error::other("backup archive is too large"));
        }
        let written = self.inner.write(buf)?;

        self.size = self.size.saturating_add(written as u64);
        Ok(written)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.inner.flush()
    }
}

fn read_manifest(path: &Path) -> Result<BackupManifest, BackupError> {
    let mut data = Vec::new();
    let f = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(path)
        .map_err(|e| err(format!("cannot open backup manifest: {e}")))?;
    if !f.metadata().map_err(err)?.is_file() {
        return Err(err("backup manifest must be a regular file"));
    }
    f.take(1024 * 1024 + 1)
        .read_to_end(&mut data)
        .map_err(err)?;
    if data.len() > 1024 * 1024 {
        return Err(err("backup manifest too large"));
    }
    serde_json::from_slice(&data).map_err(|e| err(format!("invalid backup manifest: {e}")))
}

fn valid_backup_name(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 96
        && !value.starts_with('.')
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
        && !value.contains("..")
}

fn backups_root(dirs: &Dirs, server: &str) -> Result<PathBuf, BackupError> {
    if !crate::inventory::valid_id(server) {
        return Err(BackupError(format!(
            "invalid backup server name: {server:?}"
        )));
    }
    Ok(dirs.root.join("backups").join(server))
}

pub fn backup_list(
    dirs: &Dirs,
    server: &str,
) -> Result<Vec<(PathBuf, BackupManifest)>, BackupError> {
    let dir = backups_root(dirs, server)?;
    if !dir.is_dir() {
        return Ok(Vec::new());
    }
    let mut result = Vec::new();
    let entries = fs::read_dir(&dir).map_err(|e| BackupError(e.to_string()))?;
    for entry in entries {
        let entry = entry.map_err(|e| BackupError(e.to_string()))?;
        let path = entry.path();
        if path.extension().and_then(|ext| ext.to_str()) != Some("json") {
            continue;
        }
        let manifest = read_manifest(&path)?;
        if manifest.server != server {
            return Err(BackupError(format!(
                "manifest server mismatch in {}",
                path.display()
            )));
        }
        if !valid_backup_name(&manifest.archive)
            || archive_stem(&manifest.archive, manifest.version).is_none()
        {
            return Err(BackupError(format!(
                "invalid archive name in manifest {}",
                path.display()
            )));
        }
        let stem = archive_stem(&manifest.archive, manifest.version)
            .ok_or_else(|| err("invalid archive"))?;
        let expected_manifest = format!("{stem}.json");
        if path.file_name().and_then(|name| name.to_str()) != Some(expected_manifest.as_str()) {
            return Err(BackupError(format!(
                "manifest filename does not match archive: {}",
                path.display()
            )));
        }
        result.push((path, manifest));
    }
    result.sort_by_key(|(_, manifest)| manifest.created_unix);
    Ok(result)
}

/// Verify the actual bytes, including the recovery key for v2.
pub fn latest_verified(dirs: &Dirs, server: &str) -> Result<BackupManifest, BackupError> {
    let (_, m) = backup_list(dirs, server)?
        .pop()
        .ok_or_else(|| err("no local backup"))?;
    verify_backup_for(dirs, server, &backups_root(dirs, server)?.join(m.archive))
}

pub fn verify_backup(
    dirs: &Dirs,
    server: &str,
    archive: &Path,
) -> Result<BackupManifest, BackupError> {
    verify_backup_for(dirs, server, archive)
}

/// Verifies an archive against the server/backup owner recorded in its
/// manifest. A sidecar manifest is mandatory: archives without one are never
/// accepted for restore.
pub fn verify_backup_for(
    dirs: &Dirs,
    backup_server: &str,
    archive: &Path,
) -> Result<BackupManifest, BackupError> {
    Ok(verified_data(dirs, backup_server, archive, None)?.0)
}

fn verified_data(
    dirs: &Dirs,
    backup_server: &str,
    archive: &Path,
    imported: Option<&[u8; 32]>,
) -> Result<(BackupManifest, Vec<u8>), BackupError> {
    if !crate::inventory::valid_id(backup_server) {
        return Err(BackupError(format!(
            "invalid backup server name: {backup_server:?}"
        )));
    }
    let meta = fs::symlink_metadata(archive).map_err(|e| BackupError(e.to_string()))?;
    if !meta.file_type().is_file() || meta.file_type().is_symlink() {
        return Err(BackupError("backup archive must be a regular file".into()));
    }
    if meta.len() > MAX_ARCHIVE_BYTES + 40 {
        return Err(BackupError("backup archive is too large".into()));
    }
    let archive_name = archive
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| BackupError("invalid backup archive name".into()))?;
    if !valid_backup_name(archive_name)
        || archive_stem(archive_name, 1)
            .or_else(|| archive_stem(archive_name, 2))
            .is_none()
    {
        return Err(BackupError("invalid backup archive name".into()));
    }
    let stem = archive_name
        .strip_suffix(".tar.gz")
        .or_else(|| archive_name.strip_suffix(".enb"))
        .ok_or_else(|| err("invalid archive"))?;
    let manifest_path = archive.with_file_name(format!("{stem}.json"));
    let manifest = read_manifest(&manifest_path)?;
    if archive_stem(archive_name, manifest.version).is_none() {
        return Err(BackupError("unsupported backup manifest version".into()));
    }
    if manifest.server != backup_server {
        return Err(BackupError(format!(
            "backup belongs to server {}, not {backup_server}",
            manifest.server
        )));
    }
    if manifest.archive != archive_name {
        return Err(BackupError("manifest archive name mismatch".into()));
    }
    if manifest.sha256.len() != 64 || !manifest.sha256.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(BackupError("invalid manifest checksum".into()));
    }
    let mut raw = Vec::new();
    OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(archive)
        .map_err(err)?
        .take(MAX_ARCHIVE_BYTES + 41)
        .read_to_end(&mut raw)
        .map_err(err)?;
    if raw.len() as u64 > MAX_ARCHIVE_BYTES + 40
        || raw.len() as u64 != manifest.size
        || format!("{:x}", Sha256::digest(&raw)) != manifest.sha256
    {
        return Err(err("backup checksum/size mismatch"));
    }
    let plain = if manifest.version == 2 {
        let key = match imported {
            Some(k) => *k,
            None => recovery_key(dirs, backup_server, false)?,
        };
        unseal(&key, &manifest, &raw)?
    } else {
        raw
    };
    if plain.len() as u64 > MAX_ARCHIVE_BYTES {
        return Err(err("backup archive is too large"));
    }
    validate_stream(plain.as_slice())?;
    Ok((manifest, plain))
}

pub fn validate_archive(path: &Path) -> Result<(), BackupError> {
    let meta = fs::symlink_metadata(path).map_err(|e| BackupError(e.to_string()))?;
    if !meta.file_type().is_file() || meta.file_type().is_symlink() {
        return Err(BackupError("backup archive must be a regular file".into()));
    }
    if meta.len() > MAX_ARCHIVE_BYTES {
        return Err(BackupError("backup archive is too large".into()));
    }
    let file = fs::File::open(path).map_err(|e| BackupError(e.to_string()))?;
    validate_stream(file)
}
fn validate_stream(file: impl Read) -> Result<(), BackupError> {
    let decoder = GzDecoder::new(file);
    let mut archive = Archive::new(decoder);
    let entries = archive.entries().map_err(|e| BackupError(e.to_string()))?;
    let mut env_seen = false;
    let mut count = 0usize;
    let mut extracted_bytes = 0u64;
    for entry in entries {
        let entry = entry.map_err(|e| BackupError(e.to_string()))?;
        extracted_bytes = extracted_bytes.saturating_add(entry.header().size().unwrap_or(0));
        if extracted_bytes > MAX_EXTRACTED_BYTES {
            return Err(BackupError(
                "backup archive expands beyond size limit".into(),
            ));
        }
        let raw = String::from_utf8(entry.path_bytes().to_vec())
            .map_err(|_| BackupError("non-UTF-8 archive entry".into()))?;
        if raw.starts_with('/') || raw.contains('\\') {
            return Err(BackupError(format!("unsafe archive entry: {raw}")));
        }
        if raw
            .split('/')
            .any(|part| part.is_empty() || part == "." || part == "..")
        {
            // Directory entries may have a trailing slash; strip it first.
            let trimmed = raw.trim_end_matches('/');
            if trimmed
                .split('/')
                .any(|part| part.is_empty() || part == "." || part == "..")
            {
                return Err(BackupError(format!("unsafe archive entry: {raw}")));
            }
        }
        let cleaned = raw.trim_end_matches('/');
        let kind = entry.header().entry_type();
        if !(kind.is_file() || kind.is_dir()) {
            return Err(BackupError(format!(
                "unsupported archive entry type: {raw}"
            )));
        }
        let allowed = cleaned == "opt/easynet/.env"
            || cleaned == "var/lib/easynet"
            || (cleaned.starts_with("var/lib/easynet/")
                && cleaned != "var/lib/easynet/backups"
                && !cleaned.starts_with("var/lib/easynet/backups/"))
            || cleaned == "etc/ssl/easynet-edge"
            || cleaned.starts_with("etc/ssl/easynet-edge/")
            || cleaned == "root/.acme.sh"
            || cleaned.starts_with("root/.acme.sh/")
            || cleaned == "usr/local/etc/xray"
            || cleaned.starts_with("usr/local/etc/xray/")
            || cleaned == "etc/hysteria"
            || cleaned.starts_with("etc/hysteria/")
            || cleaned == "etc/shadowsocks-rust"
            || cleaned.starts_with("etc/shadowsocks-rust/")
            || cleaned == "etc/amnezia/amneziawg"
            || cleaned.starts_with("etc/amnezia/amneziawg/");
        if !allowed {
            return Err(BackupError(format!(
                "archive entry outside backup scope: {raw}"
            )));
        }
        if cleaned == "opt/easynet/.env" {
            if !kind.is_file() {
                return Err(BackupError(".env entry is not a regular file".into()));
            }
            env_seen = true;
        }
        count += 1;
    }
    if !env_seen {
        return Err(BackupError(
            "archive does not contain opt/easynet/.env".into(),
        ));
    }
    if count == 0 {
        return Err(BackupError("empty archive".into()));
    }
    Ok(())
}

fn backup_cmd() -> String {
    "set -eu\ncd /\n[ -f opt/easynet/.env ] || { echo 'missing /opt/easynet/.env' >&2; exit 4; }\nset -- opt/easynet/.env\nfor p in var/lib/easynet etc/ssl/easynet-edge root/.acme.sh usr/local/etc/xray etc/hysteria etc/shadowsocks-rust etc/amnezia/amneziawg; do [ -e \"$p\" ] && set -- \"$@\" \"$p\"; done\ntar -czf - --exclude='var/lib/easynet/backups' \"$@\"".to_string()
}

fn restore_cmd() -> String {
    "set -eu\numask 077\nmkdir -p /opt/easynet /var/lib/easynet /etc/ssl/easynet-edge /root\ntar -xzf - -C / --no-same-owner\nchmod 600 /opt/easynet/.env\nfind /var/lib/easynet -type d -exec chmod 700 {} + 2>/dev/null || true\nfind /var/lib/easynet -type f -exec chmod 600 {} + 2>/dev/null || true\nif [ -d /root/.acme.sh ]; then chmod 700 /root/.acme.sh; chmod 600 /root/.acme.sh/account.conf 2>/dev/null || true; fi".to_string()
}

pub fn create(
    client: &Client,
    dirs: &Dirs,
    server: &str,
    host: &str,
    sudo: bool,
) -> Result<BackupManifest, BackupError> {
    dirs.ensure_root()?;
    let dir = backups_root(dirs, server)?;
    DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(&dir)
        .map_err(|e| BackupError(e.to_string()))?;
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let key = recovery_key(dirs, server, true)?;
    let base_name = format!("{now}-{:016x}", u64::from_le_bytes(random()?));
    let archive_name = format!("{base_name}.enb");
    let mut writer = LimitedWriter {
        inner: Vec::new(),
        size: 0,
    };
    let mut stderr = Vec::new();
    let code = client
        .run(
            &remote::as_root(sudo, &backup_cmd()),
            None,
            &mut writer,
            &mut stderr,
        )
        .map_err(err)?;
    if code != 0 {
        return Err(err(format!("backup failed (exit {code})")));
    }
    validate_stream(writer.inner.as_slice())?;
    let mut manifest = BackupManifest {
        version: 2,
        server: server.into(),
        host: host.into(),
        created_unix: now,
        archive: archive_name,
        sha256: String::new(),
        size: 0,
        env_keys: read_remote_env_keys(client, sudo),
    };
    let encrypted = seal(&key, &manifest, &writer.inner)?;
    manifest.sha256 = format!("{:x}", Sha256::digest(&encrypted));
    manifest.size = encrypted.len() as u64;
    state::write_private(&dir.join(&manifest.archive), &encrypted)?;
    let manifest_data =
        serde_json::to_vec_pretty(&manifest).map_err(|e| BackupError(e.to_string()))?;
    state::write_private(&dir.join(format!("{base_name}.json")), &manifest_data)?;
    Ok(manifest)
}

fn read_remote_env_keys(client: &Client, sudo: bool) -> Vec<String> {
    let out = client
        .output(&remote::as_root(
            sudo,
            "grep -E '^[[:space:]]*(export[[:space:]]+)?EASYNET_[A-Z0-9_]+=' /opt/easynet/.env 2>/dev/null | sed -E 's/^[[:space:]]*(export[[:space:]]+)?([A-Z0-9_]+)=.*/\\2/' | sort -u",
        ))
        .unwrap_or_default();
    String::from_utf8_lossy(&out)
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(str::to_string)
        .collect()
}

#[allow(clippy::too_many_arguments)]
pub fn restore(
    client: &Client,
    dirs: &Dirs,
    server: &str,
    archive: &Path,
    source_root: &Path,
    sudo: bool,
    stdout: &mut (dyn Write + Send),
    stderr: &mut (dyn Write + Send),
) -> Result<(), BackupError> {
    restore_from(
        client,
        dirs,
        server,
        archive,
        source_root,
        sudo,
        stdout,
        stderr,
    )
}

/// Restores a backup whose manifest belongs to `backup_server` onto the target
/// server already selected by the caller's SSH client.
#[allow(clippy::too_many_arguments)]
pub fn restore_from(
    client: &Client,
    dirs: &Dirs,
    backup_server: &str,
    archive: &Path,
    source_root: &Path,
    sudo: bool,
    stdout: &mut (dyn Write + Send),
    stderr: &mut (dyn Write + Send),
) -> Result<(), BackupError> {
    restore_with_migration(
        client,
        dirs,
        backup_server,
        archive,
        source_root,
        sudo,
        stdout,
        stderr,
        None,
        None,
    )
}

/// Preview a verified backup without opening a connection. No credential values
/// or archive member contents are returned to the calling CLI.
pub fn preview_restore(
    dirs: &Dirs,
    server: &str,
    archive: &Path,
    migrate_to: Option<&str>,
) -> Result<(BackupManifest, String), BackupError> {
    let (manifest, plain) = verified_data(dirs, server, archive, None)?;
    let (_, summary) = prepare_restore(plain, migrate_to)?;
    Ok((manifest, summary))
}

// Only change the selection in a transient copy. Keep every metadata entry,
// including legacy ones, until the replacement has passed a real connection test.
fn prepare_restore(
    plain: Vec<u8>,
    migrate_to: Option<&str>,
) -> Result<(Vec<u8>, String), BackupError> {
    use flate2::{Compression, write::GzEncoder};
    const SELECTORS: [&str; 3] = [
        "EASYNET_MODULE",
        "EASYNET_SERVICE_CHOICE",
        "EASYNET_PROFILE",
    ];
    if let Some(profile) = migrate_to
        && !deploy::valid_profile(profile)
    {
        return Err(err("invalid migration profile"));
    }
    let mut legacy = false;
    let mut supported = false;
    let mut seen_env = false;
    let mut builder =
        migrate_to.map(|_| tar::Builder::new(GzEncoder::new(Vec::new(), Compression::fast())));
    let mut archive = Archive::new(GzDecoder::new(plain.as_slice()));
    for entry in archive.entries().map_err(err)? {
        let mut entry = entry.map_err(err)?;
        let name = entry.path().map_err(err)?.into_owned();
        let mut header = entry.header().clone();
        if name == Path::new("opt/easynet/.env") {
            if seen_env || entry.size() > 1024 * 1024 {
                return Err(err("duplicate or oversized .env in backup"));
            }
            seen_env = true;
            let mut text = String::new();
            entry.read_to_string(&mut text).map_err(err)?;
            let env = deploy::parse_env(text.as_bytes());
            if migrate_to.is_none()
                && SELECTORS.iter().any(|key| {
                    matches!(
                        env.get(key),
                        "wireguard" | "amneziawg" | "shadowsocks" | "3" | "4"
                    )
                })
            {
                return Err(err(
                    "旧备份指定了退役协议，请用 backup restore --dry-run --migrate-to balanced 预览迁移",
                ));
            }
            if let (Some(profile), Some(out)) = (migrate_to, &mut builder) {
                let mut result = String::new();
                for line in text.split_inclusive('\n') {
                    let trimmed = line.trim_start();
                    let assignment = trimmed
                        .strip_prefix("export")
                        .filter(|rest| rest.starts_with(char::is_whitespace))
                        .unwrap_or(trimmed);
                    if assignment
                        .split_once('=')
                        .is_some_and(|(key, _)| SELECTORS.contains(&key.trim()))
                    {
                        continue;
                    }
                    result.push_str(line);
                }
                if !result.is_empty() && !result.ends_with('\n') {
                    result.push('\n');
                }
                result.push_str(&format!("EASYNET_PROFILE={profile}\n"));
                header.set_mode(0o600);
                header.set_size(result.len() as u64);
                out.append_data(&mut header, &name, result.as_bytes())
                    .map_err(err)?;
            }
            continue;
        }
        match name.to_str() {
            Some(
                "var/lib/easynet/modules/wireguard/metadata.json"
                | "var/lib/easynet/modules/shadowsocks/metadata.json",
            ) => legacy = true,
            Some(
                "var/lib/easynet/modules/hysteria2/metadata.json"
                | "var/lib/easynet/modules/xray-reality/metadata.json",
            ) => supported = true,
            _ => {}
        }
        if let Some(out) = &mut builder {
            out.append_data(&mut header, &name, entry).map_err(err)?;
        }
    }
    if !seen_env {
        return Err(err("missing backup .env"));
    }
    let summary = format!(
        "metadata files: legacy={legacy}, supported={supported}; profile={}",
        migrate_to.unwrap_or("unchanged")
    );
    if let Some(out) = builder {
        let result = out.into_inner().map_err(err)?.finish().map_err(err)?;
        if result.len() as u64 > MAX_ARCHIVE_BYTES {
            return Err(err("migrated archive too large"));
        }
        validate_stream(result.as_slice())?;
        return Ok((result, summary));
    }
    Ok((plain, summary))
}

#[allow(clippy::too_many_arguments)]
pub fn restore_with_migration(
    client: &Client,
    dirs: &Dirs,
    backup_server: &str,
    archive: &Path,
    source_root: &Path,
    sudo: bool,
    stdout: &mut (dyn Write + Send),
    stderr: &mut (dyn Write + Send),
    migrate_to: Option<&str>,
    expected_digest: Option<&str>,
) -> Result<(), BackupError> {
    let (manifest, plain) = verified_data(dirs, backup_server, archive, None)?;
    if expected_digest.is_some_and(|digest| digest != manifest.sha256) {
        return Err(err("backup changed after preview"));
    }
    let (plain, _) = prepare_restore(plain, migrate_to)?;
    if fs::metadata(source_root.join("server").join("deploy.sh")).is_err() {
        return Err(BackupError(format!(
            "{} does not contain server/deploy.sh",
            source_root.display()
        )));
    }
    let bundle = deploy::bundle(source_root).map_err(|e| BackupError(e.to_string()))?;
    let mut upload_err = Vec::new();
    let mut sink = std::io::sink();
    let mut bundle_reader = bundle.as_slice();
    let code = client
        .run(
            &remote::as_root(sudo, &deploy::upload_scripts_cmd()),
            Some(&mut bundle_reader),
            &mut sink,
            &mut upload_err,
        )
        .map_err(|e| BackupError(e.to_string()))?;
    if code != 0 {
        return Err(BackupError(format!(
            "upload scripts failed (exit {code}): {}",
            String::from_utf8_lossy(&upload_err).trim()
        )));
    }

    let mut archive_file = plain.as_slice();
    let mut restore_err = Vec::new();
    let code = client
        .run(
            &remote::as_root(sudo, &restore_cmd()),
            Some(&mut archive_file),
            &mut sink,
            &mut restore_err,
        )
        .map_err(|e| BackupError(e.to_string()))?;
    if code != 0 {
        return Err(BackupError(format!(
            "restore extract failed (exit {code}): {}",
            String::from_utf8_lossy(&restore_err).trim()
        )));
    }
    let code = client
        .run(
            &remote::as_root(sudo, &deploy::run_deploy_cmd()),
            None,
            stdout,
            stderr,
        )
        .map_err(|e| BackupError(e.to_string()))?;
    if code != 0 {
        return Err(BackupError(format!(
            "deploy after restore exited with {code}"
        )));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use flate2::Compression;
    use flate2::write::GzEncoder;
    use tar::{Builder, Header};

    fn make_archive(entries: &[(&str, &[u8], bool)]) -> (tempfile::TempDir, PathBuf) {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("backup.tar.gz");
        let file = fs::File::create(&path).unwrap();
        let encoder = GzEncoder::new(file, Compression::default());
        let mut builder = Builder::new(encoder);
        for (name, data, dir) in entries {
            let mut header = Header::new_gnu();
            header.set_size(data.len() as u64);
            header.set_mode(0o600);
            header.set_uid(0);
            header.set_gid(0);
            header.set_entry_type(if *dir {
                tar::EntryType::Directory
            } else {
                tar::EntryType::Regular
            });
            builder.append_data(&mut header, name, *data).unwrap();
        }
        let encoder = builder.into_inner().unwrap();
        let file = encoder.finish().unwrap();
        let _ = file.sync_all();
        (temp, path)
    }

    #[test]
    fn restore_migration_preserves_original_and_all_non_selector_bytes() {
        let original = b"export EASYNET_MODULE='wireguard'\nEASYNET_SERVICE_CHOICE=4\nEASYNET_PROFILE=strict\n# keep\r\nEASYNET_DOMAIN=example.com\nEASYNET_SECRET=hidden\n";
        let metadata = b"{\"schemaVersion\":1,\"enabled\":true}";
        for (old, new) in [(true, false), (true, true), (false, true), (false, false)] {
            let mut entries = vec![("opt/easynet/.env", original.as_slice(), false)];
            if old {
                entries.push((
                    "var/lib/easynet/modules/wireguard/metadata.json",
                    metadata.as_slice(),
                    false,
                ));
            }
            if new {
                entries.push((
                    "var/lib/easynet/modules/hysteria2/metadata.json",
                    metadata.as_slice(),
                    false,
                ));
            }
            let (_temp, path) = make_archive(&entries);
            let plain = fs::read(&path).unwrap();
            assert!(prepare_restore(plain.clone(), None).is_err());
            assert!(prepare_restore(plain.clone(), Some("wireguard")).is_err());
            let (migrated, report) = prepare_restore(plain.clone(), Some("compat")).unwrap();
            assert_eq!(fs::read(&path).unwrap(), plain);
            assert_eq!(
                report,
                format!("metadata files: legacy={old}, supported={new}; profile=compat")
            );
            let (again, _) = prepare_restore(migrated.clone(), Some("compat")).unwrap();
            assert_eq!(again, migrated);
            let (unchanged, _) = prepare_restore(migrated.clone(), None).unwrap();
            assert_eq!(unchanged, migrated);
            let mut archive = Archive::new(GzDecoder::new(migrated.as_slice()));
            let mut count = 0;
            for item in archive.entries().unwrap() {
                let mut item = item.unwrap();
                let mut buf = Vec::new();
                item.read_to_end(&mut buf).unwrap();
                if count == 0 {
                    assert_eq!(item.header().mode().unwrap(), 0o600);
                    assert_eq!(buf,b"# keep\r\nEASYNET_DOMAIN=example.com\nEASYNET_SECRET=hidden\nEASYNET_PROFILE=compat\n");
                } else {
                    assert_eq!(buf, metadata);
                }
                count += 1;
            }
            assert_eq!(count, entries.len());
        }
    }

    #[test]
    fn restore_migration_rejects_ambiguous_env() {
        let (_temp, path) = make_archive(&[
            ("opt/easynet/.env", b"a", false),
            ("opt/easynet/.env", b"b", false),
        ]);
        assert!(prepare_restore(fs::read(path).unwrap(), Some("compat")).is_err());
    }

    #[test]
    fn portable_recovery_and_legacy_restore() {
        let temp = tempfile::tempdir().unwrap();
        let dirs = Dirs::resolve(Some(temp.path().to_str().unwrap())).unwrap();
        let dir = backups_root(&dirs, "alpha").unwrap();
        fs::create_dir_all(&dir).unwrap();
        let (_t, path) =
            make_archive(&[("opt/easynet/.env", b"EASYNET_MODULE=wireguard\n", false)]);
        let plain = fs::read(path).unwrap();
        let mut m = BackupManifest {
            version: 1,
            server: "alpha".into(),
            host: "example.com".into(),
            created_unix: 1,
            archive: "1.tar.gz".into(),
            sha256: format!("{:x}", Sha256::digest(&plain)),
            size: plain.len() as u64,
            env_keys: vec![],
        };
        fs::write(dir.join(&m.archive), &plain).unwrap();
        fs::write(dir.join("1.json"), serde_json::to_vec(&m).unwrap()).unwrap();
        assert_eq!(latest_verified(&dirs, "alpha").unwrap(), m);
        assert!(preview_restore(&dirs, "alpha", &dir.join(&m.archive), None).is_err());
        assert_eq!(
            preview_restore(&dirs, "alpha", &dir.join(&m.archive), Some("compat"))
                .unwrap()
                .0,
            m
        );
        let key = recovery_key(&dirs, "alpha", true).unwrap();
        m.version = 2;
        m.created_unix = 2;
        m.archive = "2.enb".into();
        let mut encrypted = seal(&key, &m, &plain).unwrap();
        assert_ne!(encrypted, seal(&key, &m, &plain).unwrap());
        let save = |m: &mut BackupManifest, data: &[u8]| {
            m.sha256 = format!("{:x}", Sha256::digest(data));
            m.size = data.len() as u64;
            fs::write(dir.join(&m.archive), data).unwrap();
            fs::write(dir.join("2.json"), serde_json::to_vec(m).unwrap()).unwrap();
        };
        save(&mut m, &encrypted);
        assert!(preview_restore(&dirs, "alpha", &dir.join(&m.archive), None).is_err());
        assert_eq!(
            preview_restore(&dirs, "alpha", &dir.join(&m.archive), Some("compat"))
                .unwrap()
                .0,
            m
        );
        let other = tempfile::tempdir().unwrap();
        let fresh = Dirs {
            root: other.path().join("state"),
        };
        let doc = portable_export(&dirs, "alpha", &m.archive, false).unwrap();
        let secret = portable_export(&dirs, "alpha", &m.archive, true).unwrap();
        assert!(!doc.contains(&secret));
        assert!(portable_import(&fresh, &doc, &STANDARD.encode([0u8; 32])).is_err());
        assert!(!fresh.root.exists());
        assert_eq!(portable_import(&fresh, &doc, &secret).unwrap(), m);
        assert_eq!(portable_import(&fresh, &doc, &secret).unwrap(), m);
        assert_eq!(latest_verified(&fresh, "alpha").unwrap(), m);
        let file = temp.path().join("export.key");
        export_key(&dirs, "alpha", &file).unwrap();
        assert!(export_key(&dirs, "alpha", &file).is_err());
        fs::remove_file(key_path(&dirs, "alpha").unwrap()).unwrap();
        assert!(recovery_key(&dirs, "alpha", true).is_err());
        assert!(latest_verified(&dirs, "alpha").is_err());
        let wrong = temp.path().join("wrong");
        fs::write(&wrong, [0; 32]).unwrap();
        assert!(import_key(&dirs, "alpha", &wrong).is_err());
        import_key(&dirs, "alpha", &file).unwrap();
        assert!(import_key(&dirs, "alpha", &file).is_err());
        assert_eq!(
            verified_data(&dirs, "alpha", &dir.join(&m.archive), None)
                .unwrap()
                .1,
            plain
        );
        m.host = "other.example.com".into();
        save(&mut m, &encrypted);
        assert!(latest_verified(&dirs, "alpha").is_err());
        m.host = "example.com".into();
        encrypted[25] ^= 1;
        save(&mut m, &encrypted);
        assert!(
            latest_verified(&dirs, "alpha")
                .unwrap_err()
                .0
                .contains("authentication")
        );
    }

    #[test]
    fn verify_requires_matching_manifest_and_rejects_bad_names() {
        let temp = tempfile::tempdir().unwrap();
        let dirs = Dirs::resolve(Some(temp.path().to_str().unwrap())).unwrap();
        let (_temp2, archive) = make_archive(&[("opt/easynet/.env", b"x", false)]);
        let dest = temp.path().join("backup.tar.gz");
        fs::copy(&archive, &dest).unwrap();
        let error = verify_backup_for(&dirs, "alpha", &dest)
            .unwrap_err()
            .to_string();
        assert!(error.contains("manifest"), "{error}");
        assert!(backup_list(&dirs, "../escape").is_err());
        assert!(verify_backup_for(&dirs, "../escape", &dest).is_err());
    }

    #[test]
    fn validates_allowed_and_rejects_unsafe_entries() {
        let (_temp, path) = make_archive(&[
            ("opt/easynet/.env", b"EASYNET_DOMAIN=example.com\n", false),
            (
                "var/lib/easynet/modules/xray-reality/metadata.json",
                b"{}",
                false,
            ),
            ("etc/ssl/easynet-edge/fullchain.crt", b"cert", false),
            ("root/.acme.sh/account.conf", b"x", false),
            ("usr/local/etc/xray/config.json", b"{}", false),
            ("etc/hysteria/config.yaml", b"x", false),
            ("etc/shadowsocks-rust/config.json", b"{}", false),
            ("etc/amnezia/amneziawg/wg0.conf", b"x", false),
        ]);
        validate_archive(&path).unwrap();

        let (_temp, missing) = make_archive(&[("var/lib/easynet/country_code", b"US", false)]);
        assert!(validate_archive(&missing).is_err(), "missing .env accepted");

        let (_temp, backup) = make_archive(&[
            ("opt/easynet/.env", b"x", false),
            ("var/lib/easynet/backups/old.tar.gz", b"x", false),
        ]);
        assert!(validate_archive(&backup).is_err(), "backup dir accepted");

        let (_temp, outside) = make_archive(&[
            ("opt/easynet/.env", b"x", false),
            ("etc/passwd", b"x", false),
        ]);
        assert!(
            validate_archive(&outside).is_err(),
            "outside entry accepted"
        );
    }
}
