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

#[derive(Debug)]
pub enum StateError {
    InvalidRoot(String),
    Io(io::Error),
    RootPermissions(PathBuf),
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
