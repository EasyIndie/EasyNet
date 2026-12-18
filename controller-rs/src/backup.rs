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

use std::collections::BTreeMap;
use std::fmt;
use std::fs::{self, DirBuilder, OpenOptions};
use std::io::{Read, Write};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::{Component, Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use flate2::read::GzDecoder;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tar::Archive;

use crate::deploy;
use crate::remote::{self, Client};
use crate::state::{self, Dirs};

const MAX_ARCHIVE_BYTES: u64 = 64 * 1024 * 1024;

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

fn backups_root(dirs: &Dirs, server: &str) -> PathBuf {
    dirs.root.join("backups").join(server)
}

pub fn backup_list(
    dirs: &Dirs,
    server: &str,
) -> Result<Vec<(PathBuf, BackupManifest)>, BackupError> {
    let dir = backups_root(dirs, server);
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
        result.push((path, manifest));
    }
    result.sort_by_key(|(_, manifest)| manifest.created_unix);
    Ok(result)
}

pub fn verify_backup(
    dirs: &Dirs,
    server: &str,
    archive: &Path,
) -> Result<Option<BackupManifest>, BackupError> {
    verify_backup_for(dirs, server, archive)
}

/// Verifies an archive against the server/backup owner recorded in its
/// manifest. Used when restoring a backup onto a newly provisioned server with
/// a different local name.
pub fn verify_backup_for(
    _dirs: &Dirs,
    backup_server: &str,
    archive: &Path,
) -> Result<Option<BackupManifest>, BackupError> {
    if fs::metadata(archive)
        .map_err(|e| BackupError(e.to_string()))?
        .len()
        > MAX_ARCHIVE_BYTES
    {
        return Err(BackupError("backup archive is too large".into()));
    }
    let manifest_name = archive
        .file_name()
        .and_then(|name| name.to_str())
        .and_then(|name| name.strip_suffix(".tar.gz"))
        .map(|stem| format!("{stem}.json"));
    let manifest_path = manifest_name
        .as_ref()
        .map(|name| archive.with_file_name(name));
    let manifest = if let Some(path) = manifest_path.as_ref().filter(|path| path.is_file()) {
        let data = fs::read(path).map_err(|e| BackupError(e.to_string()))?;
        let manifest: BackupManifest = serde_json::from_slice(&data)
            .map_err(|e| BackupError(format!("invalid manifest: {e}")))?;
        if manifest.server != backup_server {
            return Err(BackupError(format!(
                "backup belongs to server {}, not {backup_server}",
                manifest.server
            )));
        }
        let data = fs::read(archive).map_err(|e| BackupError(e.to_string()))?;
        let sha = format!("{:x}", Sha256::digest(&data));
        if data.len() as u64 != manifest.size || sha != manifest.sha256 {
            return Err(BackupError("backup checksum/size mismatch".into()));
        }
        Some(manifest)
    } else {
        None
    };
    validate_archive(archive)?;
    Ok(manifest)
}

pub fn validate_archive(path: &Path) -> Result<(), BackupError> {
    let file = fs::File::open(path).map_err(|e| BackupError(e.to_string()))?;
    let decoder = GzDecoder::new(file);
    let mut archive = Archive::new(decoder);
    let entries = archive.entries().map_err(|e| BackupError(e.to_string()))?;
    let mut env_seen = false;
    let mut count = 0usize;
    for entry in entries {
        let entry = entry.map_err(|e| BackupError(e.to_string()))?;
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
    let dir = backups_root(dirs, server);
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
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&temp_path)
        .map_err(|e| BackupError(e.to_string()))?;
    let mut stderr = Vec::new();
    let code = client
        .run(
            &remote::as_root(sudo, &backup_cmd()),
            None,
            &mut file,
            &mut stderr,
        )
        .map_err(|e| {
            let _ = fs::remove_file(&temp_path);
            BackupError(e.to_string())
        })?;
    drop(file);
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
    if metadata.len() > MAX_ARCHIVE_BYTES {
        let _ = fs::remove_file(&temp_path);
        return Err(BackupError("backup archive is too large".into()));
    }
    let data = fs::read(&temp_path).map_err(|e| BackupError(e.to_string()))?;
    let sha256 = format!("{:x}", Sha256::digest(&data));
    drop(data);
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
    if fs::metadata(source_root.join("scripts").join("deploy.sh")).is_err() {
        return Err(BackupError(format!(
            "{} does not contain scripts/deploy.sh",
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
