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
//! with a JSON manifest and SHA-256. Restore validates every archive entry,
//! uploads the local scripts bundle, extracts the backup, runs the server-side
//! deploy, and leaves profile fetching to the caller.

use std::fmt;
use std::fs::{self, DirBuilder, OpenOptions};
use std::io::{Read, Write};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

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

struct HashingWriter<W: Write> {
    inner: W,
    hasher: Sha256,
    size: u64,
}

impl<W: Write> Write for HashingWriter<W> {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        let next = self.size.saturating_add(buf.len() as u64);
        if next > MAX_ARCHIVE_BYTES {
            return Err(std::io::Error::other("backup archive is too large"));
        }
        let written = self.inner.write(buf)?;
        self.hasher.update(&buf[..written]);
        self.size = self.size.saturating_add(written as u64);
        Ok(written)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.inner.flush()
    }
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
        let data = fs::read(&path).map_err(|e| BackupError(e.to_string()))?;
        let manifest: BackupManifest = serde_json::from_slice(&data)
            .map_err(|e| BackupError(format!("invalid manifest {}: {e}", path.display())))?;
        if manifest.server != server {
            return Err(BackupError(format!(
                "manifest server mismatch in {}",
                path.display()
            )));
        }
        if !valid_backup_name(&manifest.archive) || !manifest.archive.ends_with(".tar.gz") {
            return Err(BackupError(format!(
                "invalid archive name in manifest {}",
                path.display()
            )));
        }
        let stem = manifest.archive.trim_end_matches(".tar.gz");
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
    _dirs: &Dirs,
    backup_server: &str,
    archive: &Path,
) -> Result<BackupManifest, BackupError> {
    if !crate::inventory::valid_id(backup_server) {
        return Err(BackupError(format!(
            "invalid backup server name: {backup_server:?}"
        )));
    }
    let meta = fs::symlink_metadata(archive).map_err(|e| BackupError(e.to_string()))?;
    if !meta.file_type().is_file() || meta.file_type().is_symlink() {
        return Err(BackupError("backup archive must be a regular file".into()));
    }
    if meta.len() > MAX_ARCHIVE_BYTES {
        return Err(BackupError("backup archive is too large".into()));
    }
    let archive_name = archive
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| BackupError("invalid backup archive name".into()))?;
    if !valid_backup_name(archive_name) || !archive_name.ends_with(".tar.gz") {
        return Err(BackupError("invalid backup archive name".into()));
    }
    let stem = archive_name.trim_end_matches(".tar.gz");
    let manifest_path = archive.with_file_name(format!("{stem}.json"));
    let manifest_meta = fs::symlink_metadata(&manifest_path).map_err(|_| {
        BackupError("backup manifest is missing; refusing unverified restore".into())
    })?;
    if !manifest_meta.file_type().is_file() || manifest_meta.file_type().is_symlink() {
        return Err(BackupError("backup manifest must be a regular file".into()));
    }
    let data = fs::read(&manifest_path).map_err(|e| BackupError(e.to_string()))?;
    let manifest: BackupManifest =
        serde_json::from_slice(&data).map_err(|e| BackupError(format!("invalid manifest: {e}")))?;
    if manifest.version != 1 {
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
    let (sha, size) = hash_file(archive)?;
    if size != manifest.size || sha != manifest.sha256 {
        return Err(BackupError("backup checksum/size mismatch".into()));
    }
    validate_archive(archive)?;
    Ok(manifest)
}

fn hash_file(path: &Path) -> Result<(String, u64), BackupError> {
    let mut file = fs::File::open(path).map_err(|e| BackupError(e.to_string()))?;
    let mut hasher = Sha256::new();
    let mut buffer = [0u8; 64 * 1024];
    let mut size = 0u64;
    loop {
        let read = file
            .read(&mut buffer)
            .map_err(|e| BackupError(e.to_string()))?;
        if read == 0 {
            break;
        }
        size = size.saturating_add(read as u64);
        if size > MAX_ARCHIVE_BYTES {
            return Err(BackupError("backup archive is too large".into()));
        }
        hasher.update(&buffer[..read]);
    }
    Ok((format!("{:x}", hasher.finalize()), size))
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
    let base_name = format!("{now}-{}", std::process::id());
    let archive_name = format!("{base_name}.tar.gz");
    let temp_path = dir.join(format!(".tmp-{archive_name}"));
    let final_path = dir.join(&archive_name);
    let file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&temp_path)
        .map_err(|e| BackupError(e.to_string()))?;
    let mut writer = HashingWriter {
        inner: file,
        hasher: Sha256::new(),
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
        .map_err(|e| {
            let _ = fs::remove_file(&temp_path);
            BackupError(e.to_string())
        })?;
    let HashingWriter {
        inner,
        hasher,
        size,
    } = writer;
    drop(inner);
    let sha256 = format!("{:x}", hasher.finalize());
    if code != 0 {
        let _ = fs::remove_file(&temp_path);
        return Err(BackupError(format!(
            "backup failed (exit {code}): {}",
            String::from_utf8_lossy(&stderr).trim()
        )));
    }
    if let Err(error) = validate_archive(&temp_path) {
        let _ = fs::remove_file(&temp_path);
        return Err(error);
    }
    let metadata = fs::metadata(&temp_path).map_err(|e| BackupError(e.to_string()))?;
    if metadata.len() > MAX_ARCHIVE_BYTES || metadata.len() != size {
        let _ = fs::remove_file(&temp_path);
        return Err(BackupError("backup archive is too large".into()));
    }
    fs::rename(&temp_path, &final_path).map_err(|e| BackupError(e.to_string()))?;
    let env_keys = read_remote_env_keys(client, sudo);
    let manifest = BackupManifest {
        version: 1,
        server: server.to_string(),
        host: host.to_string(),
        created_unix: now,
        archive: archive_name,
        sha256,
        size: metadata.len(),
        env_keys,
    };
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
    verify_backup_for(dirs, backup_server, archive)?;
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

    let mut archive_file = fs::File::open(archive).map_err(|e| BackupError(e.to_string()))?;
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
