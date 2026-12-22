//! Local state layout of the management app:
//!
//! ```text
//! <root>/inventory/      SQLite server inventory (owned by inventory)
//! <root>/known_hosts     trusted SSH host keys (OpenSSH format)
//! <root>/profiles/<id>/  client configs fetched from a server
//! ```

use std::fmt;
use std::fs::{self, DirBuilder, OpenOptions};
use std::io::{self, Write};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt};
use std::os::unix::io::AsRawFd;
use std::path::{Component, Path, PathBuf};
use std::sync::Mutex;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use chacha20poly1305::aead::{Aead, KeyInit};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};

#[derive(Debug)]
pub enum StateError {
    InvalidRoot(String),
    Io(io::Error),
    RootPermissions(PathBuf),
    Secret(String),
    Store(String),
}

impl fmt::Display for StateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidRoot(message) => f.write_str(message),
            Self::Io(error) => error.fmt(f),
            Self::RootPermissions(path) => write!(
                f,
                "state directory {} must not be accessible by group/others (chmod 700)",
                path.display()
            ),
            Self::Secret(message) => write!(f, "secret storage error: {message}"),
            Self::Store(message) => write!(f, "state store error: {message}"),
        }
    }
}

impl std::error::Error for StateError {}

impl From<io::Error> for StateError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dirs {
    pub root: PathBuf,
}

fn clean_absolute(path: &Path) -> Option<PathBuf> {
    if !path.is_absolute() {
        return None;
    }
    let mut parts: Vec<&std::ffi::OsStr> = Vec::new();
    for component in path.components() {
        match component {
            Component::RootDir => {}
            Component::CurDir => {}
            Component::ParentDir => {
                parts.pop();
            }
            Component::Normal(part) => parts.push(part),
            Component::Prefix(_) => return None,
        }
    }
    let mut out = PathBuf::from("/");
    for part in parts {
        out.push(part);
    }
    Some(out)
}

impl Dirs {
    /// Picks the state root: explicit flag, then `$EASYNET_HOME`, then the
    /// per-user config directory (`~/Library/Application Support/EasyNet`).
    pub fn resolve(flag: Option<&str>) -> Result<Self, StateError> {
        let raw = if let Some(flag) = flag.filter(|v| !v.is_empty()) {
            flag.to_string()
        } else if let Ok(home) = std::env::var("EASYNET_HOME") {
            if home.is_empty() {
                default_root()?
            } else {
                home
            }
        } else {
            default_root()?
        };
        let cleaned = clean_absolute(Path::new(&raw)).ok_or_else(|| {
            StateError::InvalidRoot("state directory must be an absolute path".into())
        })?;
        Ok(Self { root: cleaned })
    }

    pub fn inventory(&self) -> PathBuf {
        self.root.join("inventory")
    }

    pub fn known_hosts(&self) -> PathBuf {
        self.root.join("known_hosts")
    }

    pub fn profile(&self, id: &str) -> PathBuf {
        self.root.join("profiles").join(id)
    }

    pub fn subscriptions(&self) -> PathBuf {
        self.root.join("subscriptions")
    }

    /// Creates the root (0700) if missing and refuses group/other access.
    pub fn ensure_root(&self) -> Result<(), StateError> {
        DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(&self.root)?;
        let metadata = fs::metadata(&self.root)?;
        if metadata.permissions().mode() & 0o077 != 0 {
            return Err(StateError::RootPermissions(self.root.clone()));
        }
        Ok(())
    }
}

fn default_root() -> Result<String, StateError> {
    let home = std::env::var("HOME").map_err(|_| {
        StateError::InvalidRoot("could not determine the user config directory".into())
    })?;
    Ok(format!("{home}/Library/Application Support/EasyNet"))
}

/// Advisory exclusive lock for read-modify-write state files. The lock is
/// released when the returned file handle is dropped.
pub struct StateLock {
    _file: fs::File,
}

pub fn lock_exclusive(lock_path: &Path) -> Result<StateLock, StateError> {
    let parent = lock_path
        .parent()
        .ok_or_else(|| StateError::InvalidRoot("lock path has no parent".into()))?;
    DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(parent)?;
    let file = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .mode(0o600)
        .open(lock_path)?;
    loop {
        let rc = unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX) };
        if rc == 0 {
            return Ok(StateLock { _file: file });
        }
        let error = io::Error::last_os_error();
        if error.kind() == io::ErrorKind::Interrupted {
            continue;
        }
        return Err(StateError::Io(error));
    }
}

const SECRET_MAGIC: &[u8] = b"EASYNET-SECRET-V1\n";
static SECRET_KEY: Mutex<Option<[u8; 32]>> = Mutex::new(None);

fn parse_env_secret_key() -> Option<[u8; 32]> {
    let raw = std::env::var("EASYNET_STATE_KEY").ok()?;
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let bytes = if trimmed.len() == 64 && trimmed.bytes().all(|b| b.is_ascii_hexdigit()) {
        let mut out = [0u8; 32];
        for (index, chunk) in trimmed.as_bytes().chunks(2).enumerate() {
            let text = std::str::from_utf8(chunk).ok()?;
            out[index] = u8::from_str_radix(text, 16).ok()?;
        }
        out.to_vec()
    } else {
        BASE64.decode(trimmed).ok()?
    };
    if bytes.len() == 32 {
        let mut key = [0u8; 32];
        key.copy_from_slice(&bytes);
        Some(key)
    } else {
        None
    }
}

fn configured_key() -> Option<[u8; 32]> {
    if let Ok(guard) = SECRET_KEY.lock()
        && let Some(key) = *guard
    {
        return Some(key);
    }
    parse_env_secret_key()
}

/// Installs the process-wide 32-byte master key used to encrypt local secrets
/// at rest. Platform hosts load it from Keychain/Keystore and call this once.
pub fn set_secret_key(key: &[u8]) -> Result<(), StateError> {
    if key.len() != 32 {
        return Err(StateError::Secret(
            "master key must be exactly 32 bytes".into(),
        ));
    }
    let mut out = [0u8; 32];
    out.copy_from_slice(key);
    let mut guard = SECRET_KEY
        .lock()
        .map_err(|_| StateError::Secret("secret key lock poisoned".into()))?;
    *guard = Some(out);
    Ok(())
}

pub fn clear_secret_key() {
    if let Ok(mut guard) = SECRET_KEY.lock() {
        *guard = None;
    }
}

pub fn secret_key_configured() -> bool {
    configured_key().is_some()
}

/// Initializes the platform secret key: macOS login Keychain (creating an item
/// if necessary), otherwise `$EASYNET_STATE_KEY` (64 hex chars or base64).
pub fn init_platform_secret_key() -> Result<(), StateError> {
    #[cfg(target_os = "macos")]
    {
        const SERVICE: &str = "com.easynet.app";
        const ACCOUNT: &str = "state-secret-key-v1";
        const LEGACY_SERVICES: [&str; 2] = ["com.easynet.macos", "com.easynet.ios"];
        let existing = security_framework::passwords::get_generic_password(SERVICE, ACCOUNT);
        let key = match existing {
            Ok(bytes) if bytes.len() == 32 => bytes,
            Ok(_) => {
                return Err(StateError::Secret(
                    "keychain master key has invalid length".into(),
                ));
            }
            Err(error) if error.code() == -25300 => {
                let mut migrated: Option<Vec<u8>> = None;
                for legacy in LEGACY_SERVICES {
                    if let Ok(bytes) =
                        security_framework::passwords::get_generic_password(legacy, ACCOUNT)
                        && bytes.len() == 32
                    {
                        let _ = security_framework::passwords::set_generic_password(
                            SERVICE, ACCOUNT, &bytes,
                        );
                        migrated = Some(bytes);
                        break;
                    }
                }
                match migrated {
                    Some(bytes) => bytes,
                    None => {
                        let mut key = vec![0u8; 32];
                        getrandom::getrandom(&mut key).map_err(|e| {
                            StateError::Secret(format!("random key generation failed: {e}"))
                        })?;
                        security_framework::passwords::set_generic_password(SERVICE, ACCOUNT, &key)
                            .map_err(|e| {
                                StateError::Secret(format!("cannot store keychain master key: {e}"))
                            })?;
                        key
                    }
                }
            }
            Err(error) => {
                if let Some(env_key) = parse_env_secret_key() {
                    env_key.to_vec()
                } else {
                    return Err(StateError::Secret(format!(
                        "cannot read keychain master key: {error}"
                    )));
                }
            }
        };
        set_secret_key(&key)
    }
    #[cfg(not(target_os = "macos"))]
    {
        if let Some(key) = parse_env_secret_key() {
            set_secret_key(&key)
        } else {
            Ok(())
        }
    }
}

fn encrypt_with_key(key: &[u8; 32], data: &[u8]) -> Result<Vec<u8>, StateError> {
    let cipher = XChaCha20Poly1305::new_from_slice(key)
        .map_err(|_| StateError::Secret("invalid encryption key".into()))?;
    let mut nonce = [0u8; 24];
    getrandom::getrandom(&mut nonce)
        .map_err(|e| StateError::Secret(format!("random nonce generation failed: {e}")))?;
    let nonce_ref: &XNonce = (&nonce).into();
    let ciphertext = cipher
        .encrypt(nonce_ref, data)
        .map_err(|_| StateError::Secret("secret encryption failed".into()))?;
    let mut payload = Vec::with_capacity(24 + ciphertext.len());
    payload.extend_from_slice(&nonce);
    payload.extend_from_slice(&ciphertext);
    let encoded = BASE64.encode(payload);
    let mut out = Vec::with_capacity(SECRET_MAGIC.len() + encoded.len() + 1);
    out.extend_from_slice(SECRET_MAGIC);
    out.extend_from_slice(encoded.as_bytes());
    out.push(b'\n');
    Ok(out)
}

fn decrypt_with_key(key: &[u8; 32], envelope: &[u8]) -> Result<Vec<u8>, StateError> {
    let body = envelope
        .strip_prefix(SECRET_MAGIC)
        .ok_or_else(|| StateError::Secret("invalid secret envelope".into()))?;
    let text = std::str::from_utf8(body)
        .map_err(|_| StateError::Secret("invalid secret envelope encoding".into()))?
        .trim();
    let payload = BASE64
        .decode(text)
        .map_err(|_| StateError::Secret("invalid secret envelope base64".into()))?;
    if payload.len() < 24 + 16 {
        return Err(StateError::Secret("secret envelope is truncated".into()));
    }
    let cipher = XChaCha20Poly1305::new_from_slice(key)
        .map_err(|_| StateError::Secret("invalid encryption key".into()))?;
    let nonce_slice: &[u8; 24] = payload[..24]
        .try_into()
        .map_err(|_| StateError::Secret("invalid secret nonce".into()))?;
    let nonce_ref: &XNonce = nonce_slice.into();
    cipher.decrypt(nonce_ref, &payload[24..]).map_err(|_| {
        StateError::Secret("secret decryption failed (wrong key or corrupted data)".into())
    })
}

fn write_secret_with_key(
    path: &Path,
    data: &[u8],
    key: Option<&[u8; 32]>,
) -> Result<(), StateError> {
    if let Some(key) = key {
        let envelope = encrypt_with_key(key, data)?;
        write_private(path, &envelope)
    } else {
        write_private(path, data)
    }
}

fn read_secret_with_key(path: &Path, key: Option<&[u8; 32]>) -> Result<Vec<u8>, StateError> {
    let raw = fs::read(path)?;
    if raw.starts_with(SECRET_MAGIC) {
        let key = key.ok_or_else(|| {
            StateError::Secret("encrypted state requires an unlocked platform key".into())
        })?;
        decrypt_with_key(key, &raw)
    } else {
        Ok(raw)
    }
}

/// Writes a secret file, encrypting it with the configured master key. Without
/// a configured key it falls back to mode-0600 plaintext for CLI/tests.
pub fn write_secret(path: &Path, data: &[u8]) -> Result<(), StateError> {
    let key = configured_key();
    write_secret_with_key(path, data, key.as_ref())
}

/// Reads a secret file. Legacy plaintext files remain readable so upgrades can
/// migrate them on first write; encrypted files require the correct key.
pub fn read_secret(path: &Path) -> Result<Vec<u8>, StateError> {
    let key = configured_key();
    read_secret_with_key(path, key.as_ref())
}

fn migrate_with_key(root: &Path, key: Option<&[u8; 32]>) -> Result<usize, StateError> {
    let Some(key) = key else {
        return Ok(0);
    };
    let mut migrated = 0usize;
    fn walk(
        dir: &Path,
        key: &[u8; 32],
        filter: &dyn Fn(&Path) -> bool,
        migrated: &mut usize,
    ) -> Result<(), StateError> {
        let Ok(entries) = fs::read_dir(dir) else {
            return Ok(());
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let Ok(meta) = fs::symlink_metadata(&path) else {
                continue;
            };
            if meta.file_type().is_symlink() {
                continue;
            }
            if meta.is_dir() {
                walk(&path, key, filter, migrated)?;
            } else if meta.is_file() && filter(&path) {
                let raw = fs::read(&path)?;
                if !raw.starts_with(SECRET_MAGIC) {
                    let envelope = encrypt_with_key(key, &raw)?;
                    write_private(&path, &envelope)?;
                    *migrated += 1;
                }
            }
        }
        Ok(())
    }
    let always = |_path: &Path| true;
    walk(
        &root.join("ssh"),
        key,
        &|path| path.extension().and_then(|e| e.to_str()) != Some("pub"),
        &mut migrated,
    )?;
    walk(&root.join("providers"), key, &always, &mut migrated)?;
    walk(
        &root.join("recovery"),
        key,
        &|p| p.extension().is_some_and(|e| e == "key"),
        &mut migrated,
    )?;
    walk(&root.join("dns"), key, &always, &mut migrated)?;
    walk(
        &root.join("subscriptions"),
        key,
        &|path| {
            !matches!(
                path.file_name().and_then(|n| n.to_str()),
                Some("index.json" | "index.lock" | ".index.lock")
            )
        },
        &mut migrated,
    )?;
    walk(&root.join("profiles"), key, &always, &mut migrated)?;
    walk(
        &root.join("accounts").join("cloud"),
        key,
        &|path| path.extension().and_then(|e| e.to_str()) == Some("key"),
        &mut migrated,
    )?;
    walk(
        &root.join("accounts").join("dns"),
        key,
        &|path| {
            path.file_name().and_then(|n| n.to_str()) == Some("cloudflare.json")
                && path
                    .parent()
                    .and_then(|parent| parent.file_name())
                    .and_then(|name| name.to_str())
                    == Some("dns")
        },
        &mut migrated,
    )?;
    Ok(migrated)
}

/// Encrypts legacy plaintext secret files under known state directories. Safe
/// to call repeatedly; already encrypted files are untouched.
pub fn migrate_plaintext_secrets(root: &Path) -> Result<usize, StateError> {
    let key = configured_key();
    migrate_with_key(root, key.as_ref())
}

/// Writes data to path with mode 0600, creating parent dirs 0700, atomically.
pub fn write_private(path: &Path, data: &[u8]) -> Result<(), StateError> {
    let parent = path
        .parent()
        .ok_or_else(|| StateError::InvalidRoot("output path has no parent".into()))?;
    DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(parent)?;
    let pid = std::process::id();
    let mut attempt = 0u64;
    let (mut file, temp_path) = loop {
        let temp_path = parent.join(format!(".tmp-{pid}-{attempt}"));
        match OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&temp_path)
        {
            Ok(file) => break (file, temp_path),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists && attempt < 1000 => {
                attempt += 1;
            }
            Err(error) => return Err(StateError::Io(error)),
        }
    };
    let result = (|| -> io::Result<()> {
        file.write_all(data)?;
        file.flush()?;
        drop(file);
        fs::rename(&temp_path, path)?;
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temp_path);
    }
    result.map_err(StateError::Io)
}

/// Legacy alias used by the CLI layer.
pub fn resolve(flag: Option<&str>) -> Result<Dirs, StateError> {
    Dirs::resolve(flag)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn secret_envelope_roundtrip_and_wrong_key_rejected() {
        let key = [7u8; 32];
        let wrong = [9u8; 32];
        let envelope = encrypt_with_key(&key, b"sensitive-secret").unwrap();
        assert!(envelope.starts_with(SECRET_MAGIC));
        assert_eq!(
            decrypt_with_key(&key, &envelope).unwrap(),
            b"sensitive-secret"
        );
        assert!(decrypt_with_key(&wrong, &envelope).is_err());
    }

    #[test]
    fn secret_file_roundtrip_and_legacy_plaintext_support() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("secret.txt");
        let key = [5u8; 32];
        let wrong = [6u8; 32];
        write_secret_with_key(&path, b"secret-data", Some(&key)).unwrap();
        let raw = fs::read(&path).unwrap();
        assert!(raw.starts_with(SECRET_MAGIC));
        assert_eq!(
            read_secret_with_key(&path, Some(&key)).unwrap(),
            b"secret-data"
        );
        assert!(read_secret_with_key(&path, Some(&wrong)).is_err());
        assert!(read_secret_with_key(&path, None).is_err());
        write_secret_with_key(&path, b"legacy-data", None).unwrap();
        assert_eq!(read_secret_with_key(&path, None).unwrap(), b"legacy-data");
        assert_eq!(
            read_secret_with_key(&path, Some(&key)).unwrap(),
            b"legacy-data"
        );
    }

    #[test]
    fn migration_encrypts_legacy_secret_files_only_once() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        fs::create_dir_all(root.join("ssh")).unwrap();
        fs::create_dir_all(root.join("providers")).unwrap();
        fs::create_dir_all(root.join("subscriptions/sub-demo")).unwrap();
        fs::create_dir_all(root.join("recovery")).unwrap();
        fs::write(root.join("recovery/demo.key"), [4; 32]).unwrap();
        fs::write(root.join("recovery/demo.lock"), []).unwrap();
        fs::write(root.join("ssh/id_ed25519"), b"private key").unwrap();
        fs::write(root.join("providers/vultr.key"), b"api-key").unwrap();
        fs::write(root.join("subscriptions/sub-demo/meta.json"), b"{}").unwrap();
        fs::write(root.join("subscriptions/index.json"), b"{}").unwrap();
        let key = [3u8; 32];
        assert_eq!(migrate_with_key(root, Some(&key)).unwrap(), 4);
        assert!(
            fs::read(root.join("ssh/id_ed25519"))
                .unwrap()
                .starts_with(SECRET_MAGIC)
        );
        assert!(
            !fs::read(root.join("subscriptions/index.json"))
                .unwrap()
                .starts_with(SECRET_MAGIC)
        );
        assert_eq!(migrate_with_key(root, Some(&key)).unwrap(), 0);
    }

    #[test]
    fn resolve_cleans_absolute_path_and_rejects_relative() {
        let dirs = Dirs::resolve(Some("/private//tmp/./state/../final/")).unwrap();
        assert_eq!(dirs.root, PathBuf::from("/private/tmp/final"));
        assert_eq!(
            dirs.inventory(),
            PathBuf::from("/private/tmp/final/inventory")
        );
        assert_eq!(
            dirs.known_hosts(),
            PathBuf::from("/private/tmp/final/known_hosts")
        );
        assert_eq!(
            dirs.profile("alpha"),
            PathBuf::from("/private/tmp/final/profiles/alpha")
        );
        assert!(Dirs::resolve(Some("relative")).is_err());
    }

    #[test]
    fn ensure_root_and_write_private() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("root");
        let dirs = Dirs { root: root.clone() };
        dirs.ensure_root().unwrap();
        assert_eq!(
            fs::metadata(&root).unwrap().permissions().mode() & 0o777,
            0o700
        );
        let target = dirs.profile("alpha").join("singbox");
        write_private(&target, b"first").unwrap();
        assert_eq!(fs::read(&target).unwrap(), b"first");
        assert_eq!(
            fs::metadata(&target).unwrap().permissions().mode() & 0o777,
            0o600
        );
        write_private(&target, b"second").unwrap();
        assert_eq!(fs::read(&target).unwrap(), b"second");
        let leftovers: Vec<_> = fs::read_dir(target.parent().unwrap())
            .unwrap()
            .filter_map(|entry| entry.ok())
            .filter(|entry| entry.file_name().to_string_lossy().starts_with(".tmp-"))
            .collect();
        assert!(leftovers.is_empty());

        let loose = temp.path().join("loose");
        fs::create_dir(&loose).unwrap();
        fs::set_permissions(&loose, fs::Permissions::from_mode(0o755)).unwrap();
        let loose_dirs = Dirs { root: loose };
        assert!(matches!(
            loose_dirs.ensure_root(),
            Err(StateError::RootPermissions(_))
        ));
    }
}
