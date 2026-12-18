use std::fs::{self, DirBuilder, File, OpenOptions};
use std::io::Read;
use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt};
use std::os::unix::io::{AsRawFd, IntoRawFd};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use rusqlite::{Connection, OpenFlags, params};

use super::model::{
    InventoryError, MAX_GENERATION, MAX_SNAPSHOT, Snapshot, Target, change, decode_snapshot,
};
use crate::privatepath::{self, Kind};

const PHYSICAL_SCHEMA: &str = "CREATE TABLE inventory (singleton INTEGER PRIMARY KEY CHECK(singleton=1), schema_version INTEGER NOT NULL CHECK(schema_version=1), generation INTEGER NOT NULL CHECK(generation>=0 AND generation<=9223372036854775806), snapshot BLOB NOT NULL) STRICT";
const MAX_DATABASE: u64 = 4 << 20;

#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct StorageFaults {
    pub before_commit: bool,
    pub rollback: bool,
    pub close: bool,
    pub commit: bool,
}

struct HeldState {
    path: PathBuf,
    dir: Option<File>,
    lock: Option<File>,
    initial: bool,
    faults: Option<StorageFaults>,
}

fn supported() -> bool {
    cfg!(any(
        target_os = "macos",
        target_os = "linux",
        target_os = "android",
        target_os = "ios"
    )) && unsafe { libc::getuid() > 0 && libc::getuid() == libc::geteuid() }
}

fn check_object(path: &Path, ancestor: bool, kind: Kind) -> Result<(), InventoryError> {
    privatepath::check_object(path, ancestor, kind).map_err(|_| InventoryError::UnsafePath)
}

fn check_path(path: &Path) -> Result<(), InventoryError> {
    privatepath::check_path(path).map_err(|_| InventoryError::UnsafePath)
}

fn same_file(file: &File, path: &Path) -> bool {
    let Ok(a) = file.metadata() else {
        return false;
    };
    let Ok(b) = fs::symlink_metadata(path) else {
        return false;
    };
    a.dev() == b.dev() && a.ino() == b.ino()
}

fn close_file(file: File) -> bool {
    let fd = file.into_raw_fd();
    unsafe { libc::close(fd) == 0 }
}

impl HeldState {
    fn close(&mut self) -> Result<(), InventoryError> {
        let mut failed = false;
        if let Some(lock) = self.lock.take() {
            if unsafe { libc::flock(lock.as_raw_fd(), libc::LOCK_UN) } != 0 {
                failed = true;
            }
            if !close_file(lock) {
                failed = true;
            }
        }
        if let Some(dir) = self.dir.take()
            && !close_file(dir)
        {
            failed = true;
        }
        if failed {
            Err(InventoryError::Storage)
        } else {
            Ok(())
        }
    }

    fn check(&self) -> Result<(), InventoryError> {
        check_path(&self.path)?;
        check_object(&self.path, false, Kind::Directory)?;
        let dir = self.dir.as_ref().ok_or(InventoryError::UnsafePath)?;
        if !same_file(dir, &self.path) {
            return Err(InventoryError::UnsafePath);
        }
        let lock_path = self.path.join("inventory.lock");
        check_object(&lock_path, false, Kind::File)?;
        let lock = self.lock.as_ref().ok_or(InventoryError::UnsafePath)?;
        if !same_file(lock, &lock_path) {
            return Err(InventoryError::UnsafePath);
        }
        let entries = fs::read_dir(&self.path).map_err(|_| InventoryError::UnsafePath)?;
        let mut count = 0usize;
        let mut saw_db = false;
        let mut saw_lock = false;
        for entry in entries {
            let entry = entry.map_err(|_| InventoryError::UnsafePath)?;
            count += 1;
            let name = entry.file_name();
            match name.to_str() {
                Some("inventory.db") => saw_db = true,
                Some("inventory.lock") => saw_lock = true,
                _ => return Err(InventoryError::Recovery),
            }
        }
        if count != 2 || !saw_db || !saw_lock {
            return Err(InventoryError::Recovery);
        }
        let db_path = self.path.join("inventory.db");
        check_object(&db_path, false, Kind::File)?;
        let metadata = fs::symlink_metadata(&db_path).map_err(|_| InventoryError::UnsafePath)?;
        if metadata.len() > MAX_DATABASE {
            return Err(InventoryError::InvalidStore);
        }
        Ok(())
    }

    fn header(&self, allow_empty: bool) -> Result<(), InventoryError> {
        let path = self.path.join("inventory.db");
        let mut file = OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_NOFOLLOW | libc::O_CLOEXEC)
            .open(&path)
            .map_err(|_| InventoryError::UnsafePath)?;
        let metadata = file.metadata().map_err(|_| InventoryError::UnsafePath)?;
        if !same_file(&file, &path) {
            return Err(InventoryError::UnsafePath);
        }
        if allow_empty && metadata.len() == 0 {
            if close_file(file) {
                return Ok(());
            }
            return Err(InventoryError::Storage);
        }
        let mut header = [0u8; 100];
        let read_ok = file.read_exact(&mut header).is_ok();
        let close_ok = close_file(file);
        if !read_ok || !close_ok || &header[0..16] != b"SQLite format 3\0" {
            return Err(InventoryError::InvalidStore);
        }
        if header[18] != 1 || header[19] != 1 {
            return Err(InventoryError::Recovery);
        }
        Ok(())
    }

    fn connect(&mut self, write: bool) -> Result<Connection, InventoryError> {
        self.check()?;
        self.header(write && self.initial)?;
        self.initial = false;
        let path = self.path.join("inventory.db");
        let flags = if write {
            OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX
        } else {
            OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX
        };
        let conn =
            Connection::open_with_flags(&path, flags).map_err(|_| InventoryError::InvalidStore)?;
        let version: Result<String, rusqlite::Error> =
            conn.query_row("SELECT sqlite_version()", [], |row| row.get(0));
        match version {
            Ok(v) if v == rusqlite::version() => Ok(conn),
            _ => Err(InventoryError::Unsupported),
        }
    }

    fn read(&mut self) -> Result<Snapshot, InventoryError> {
        let conn = self.connect(false)?;
        let snapshot = read_snapshot(&conn);
        let closed = close_connection(conn);
        match snapshot {
            Ok(snapshot) => {
                closed?;
                Ok(snapshot)
            }
            Err(error) => Err(error),
        }
    }
}

fn acquire(path: &Path) -> Result<HeldState, InventoryError> {
    if !supported() {
        return Err(InventoryError::Unsupported);
    }
    check_path(path)?;
    check_object(path, false, Kind::Directory)?;
    let dir = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_DIRECTORY | libc::O_NOFOLLOW | libc::O_CLOEXEC)
        .open(path)
        .map_err(|_| InventoryError::UnsafePath)?;
    let lock_path = path.join("inventory.lock");
    check_object(&lock_path, false, Kind::File)?;
    let lock = OpenOptions::new()
        .read(true)
        .write(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_CLOEXEC)
        .open(&lock_path)
        .map_err(|_| InventoryError::UnsafePath)?;
    let mut held = HeldState {
        path: path.to_path_buf(),
        dir: Some(dir),
        lock: Some(lock),
        initial: false,
        faults: None,
    };
    let deadline = Instant::now() + Duration::from_secs(2);
    loop {
        let locked = unsafe {
            libc::flock(
                held.lock.as_ref().unwrap().as_raw_fd(),
                libc::LOCK_EX | libc::LOCK_NB,
            ) == 0
        };
        if locked {
            break;
        }
        if Instant::now() > deadline {
            let _ = held.close();
            return Err(InventoryError::Busy);
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    if let Err(error) = held.check() {
        let _ = held.close();
        return Err(error);
    }
    Ok(held)
}

fn close_connection(conn: Connection) -> Result<(), InventoryError> {
    conn.close().map_err(|_| InventoryError::Storage)
}

fn read_snapshot(conn: &Connection) -> Result<Snapshot, InventoryError> {
    let mut statement = conn
        .prepare("SELECT type,name,tbl_name,sql FROM sqlite_schema ORDER BY name")
        .map_err(|_| InventoryError::InvalidStore)?;
    let mut rows = statement
        .query([])
        .map_err(|_| InventoryError::InvalidStore)?;
    let mut count = 0usize;
    while let Some(row) = rows.next().map_err(|_| InventoryError::InvalidStore)? {
        let kind: String = row.get(0).map_err(|_| InventoryError::InvalidStore)?;
        let name: String = row.get(1).map_err(|_| InventoryError::InvalidStore)?;
        let table: String = row.get(2).map_err(|_| InventoryError::InvalidStore)?;
        let definition: Option<String> = row.get(3).map_err(|_| InventoryError::InvalidStore)?;
        if kind != "table"
            || name != "inventory"
            || table != "inventory"
            || definition.as_deref() != Some(PHYSICAL_SCHEMA)
        {
            return Err(InventoryError::InvalidStore);
        }
        count += 1;
    }
    if count != 1 {
        return Err(InventoryError::InvalidStore);
    }

    let mut statement = conn
        .prepare("PRAGMA integrity_check")
        .map_err(|_| InventoryError::InvalidStore)?;
    let mut rows = statement
        .query([])
        .map_err(|_| InventoryError::InvalidStore)?;
    let mut count = 0usize;
    while let Some(row) = rows.next().map_err(|_| InventoryError::InvalidStore)? {
        let result: String = row.get(0).map_err(|_| InventoryError::InvalidStore)?;
        if result != "ok" {
            return Err(InventoryError::InvalidStore);
        }
        count += 1;
    }
    if count != 1 {
        return Err(InventoryError::InvalidStore);
    }

    let mut statement = conn
        .prepare(
            "SELECT singleton,schema_version,generation,snapshot,typeof(singleton),typeof(schema_version),typeof(generation),typeof(snapshot) FROM inventory",
        )
        .map_err(|_| InventoryError::InvalidStore)?;
    let mut rows = statement
        .query([])
        .map_err(|_| InventoryError::InvalidStore)?;
    let row = rows
        .next()
        .map_err(|_| InventoryError::InvalidStore)?
        .ok_or(InventoryError::InvalidStore)?;
    let singleton: i64 = row.get(0).map_err(|_| InventoryError::InvalidStore)?;
    let version: i64 = row.get(1).map_err(|_| InventoryError::InvalidStore)?;
    let generation: i64 = row.get(2).map_err(|_| InventoryError::InvalidStore)?;
    let blob: Vec<u8> = row.get(3).map_err(|_| InventoryError::InvalidStore)?;
    let type_singleton: String = row.get(4).map_err(|_| InventoryError::InvalidStore)?;
    let type_version: String = row.get(5).map_err(|_| InventoryError::InvalidStore)?;
    let type_generation: String = row.get(6).map_err(|_| InventoryError::InvalidStore)?;
    let type_snapshot: String = row.get(7).map_err(|_| InventoryError::InvalidStore)?;
    if singleton != 1
        || version != 1
        || type_singleton != "integer"
        || type_version != "integer"
        || type_generation != "integer"
        || type_snapshot != "blob"
        || blob.len() > MAX_SNAPSHOT
    {
        return Err(InventoryError::InvalidStore);
    }
    let snapshot = decode_snapshot(&blob).map_err(|_| InventoryError::InvalidStore)?;
    if snapshot.generation != generation {
        return Err(InventoryError::InvalidStore);
    }
    if rows
        .next()
        .map_err(|_| InventoryError::InvalidStore)?
        .is_some()
    {
        return Err(InventoryError::InvalidStore);
    }
    Ok(snapshot)
}

fn configure_writer(conn: &Connection) -> Result<(), InventoryError> {
    let journal: String = conn
        .query_row("PRAGMA journal_mode=DELETE", [], |row| row.get(0))
        .map_err(|_| InventoryError::Storage)?;
    if journal != "delete" {
        return Err(InventoryError::Storage);
    }
    conn.execute_batch("PRAGMA synchronous=EXTRA")
        .map_err(|_| InventoryError::Storage)?;
    conn.execute_batch("PRAGMA fullfsync=ON")
        .map_err(|_| InventoryError::Storage)?;
    let journal: String = conn
        .query_row("PRAGMA journal_mode", [], |row| row.get(0))
        .map_err(|_| InventoryError::Storage)?;
    let sync: i64 = conn
        .query_row("PRAGMA synchronous", [], |row| row.get(0))
        .map_err(|_| InventoryError::Storage)?;
    let fullfsync: i64 = conn
        .query_row("PRAGMA fullfsync", [], |row| row.get(0))
        .map_err(|_| InventoryError::Storage)?;
    if journal != "delete" || sync != 3 || fullfsync != 1 {
        return Err(InventoryError::Storage);
    }
    Ok(())
}

fn write_snapshot(
    held: &mut HeldState,
    initial: bool,
    action: &str,
    id: &str,
    target: Option<Target>,
    expected: i64,
) -> Result<Snapshot, InventoryError> {
    let conn = held.connect(true)?;
    let faults = held.faults;
    let mut began = false;
    let mut wrote = false;
    let mut attempted = false;
    let mut committed = false;
    let result = (|| -> Result<Snapshot, InventoryError> {
        configure_writer(&conn)?;
        conn.execute_batch("BEGIN IMMEDIATE")
            .map_err(|_| InventoryError::Storage)?;
        began = true;
        let snapshot = if initial {
            let snapshot = Snapshot {
                schema_version: 1,
                generation: 0,
                targets: Vec::new(),
            };
            wrote = true;
            conn.execute_batch(PHYSICAL_SCHEMA)
                .map_err(|_| InventoryError::Storage)?;
            snapshot
        } else {
            let snapshot = read_snapshot(&conn)?;
            change(
                snapshot,
                action,
                id,
                target.ok_or(InventoryError::Invalid)?,
                expected,
            )?
        };
        let blob = snapshot.canonical()?;
        wrote = true;
        if initial {
            conn.execute(
                "INSERT INTO inventory(singleton,schema_version,generation,snapshot) VALUES(1,1,0,?)",
                params![blob.as_slice()],
            )
            .map_err(|_| InventoryError::Storage)?;
        } else {
            let affected = conn
                .execute(
                    "UPDATE inventory SET generation=?,snapshot=? WHERE singleton=1 AND generation=?",
                    params![snapshot.generation, blob.as_slice(), expected],
                )
                .map_err(|_| InventoryError::Storage)?;
            if affected != 1 {
                return Err(InventoryError::Conflict);
            }
        }
        if faults.is_some_and(|f| f.before_commit) {
            return Err(InventoryError::Storage);
        }
        attempted = true;
        let commit_ok = conn.execute_batch("COMMIT").is_ok();
        committed = commit_ok;
        if !commit_ok || faults.is_some_and(|f| f.commit) {
            return Err(InventoryError::CommitUnknown);
        }
        Ok(snapshot)
    })();
    let mut result = result;
    if began && !committed {
        let mut rollback_ok = conn.execute_batch("ROLLBACK").is_ok();
        if faults.is_some_and(|f| f.rollback) {
            rollback_ok = false;
        }
        if !rollback_ok {
            result = Err(if wrote || attempted {
                InventoryError::CommitUnknown
            } else {
                InventoryError::Recovery
            });
        }
    }
    let mut closed_ok = close_connection(conn).is_ok();
    if faults.is_some_and(|f| f.close) {
        closed_ok = false;
    }
    if attempted && (result.is_err() || !closed_ok) {
        result = Err(InventoryError::CommitUnknown);
    } else if !closed_ok {
        if wrote {
            result = Err(InventoryError::CommitUnknown);
        } else if result.is_ok() {
            result = Err(InventoryError::Storage);
        }
    }
    result
}

pub fn list(path: &Path) -> Result<Snapshot, InventoryError> {
    let mut held = acquire(path)?;
    let snapshot = held.read();
    let closed = held.close();
    match snapshot {
        Ok(snapshot) => {
            closed?;
            Ok(snapshot)
        }
        Err(error) => Err(error),
    }
}

pub fn init(path: &Path) -> Result<Snapshot, InventoryError> {
    if !supported() {
        return Err(InventoryError::Unsupported);
    }
    check_path(path)?;
    match fs::symlink_metadata(path) {
        Ok(_) => return Err(InventoryError::Refused),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(_) => return Err(InventoryError::Refused),
    }
    DirBuilder::new()
        .mode(0o700)
        .create(path)
        .map_err(|_| InventoryError::Storage)?;
    for name in ["inventory.lock", "inventory.db"] {
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .create_new(true)
            .mode(0o600)
            .custom_flags(libc::O_CLOEXEC)
            .open(path.join(name))
            .map_err(|_| InventoryError::Storage)?;
        if !close_file(file) {
            return Err(InventoryError::Storage);
        }
    }
    let mut held = acquire(path)?;
    held.initial = true;
    let committed = write_snapshot(&mut held, true, "", "", None, 0);
    let closed = held.close();
    match committed {
        Ok(snapshot) => {
            if closed.is_err() {
                Err(InventoryError::CommitUnknown)
            } else {
                Ok(snapshot)
            }
        }
        Err(error) => Err(error),
    }
}

pub fn mutate(
    path: &Path,
    action: &str,
    id: &str,
    target: Target,
    expected: i64,
) -> Result<Snapshot, InventoryError> {
    if !matches!(action, "add" | "update" | "remove")
        || !super::valid_id(id)
        || !(0..=MAX_GENERATION).contains(&expected)
    {
        return Err(InventoryError::Invalid);
    }
    if action != "remove" && (target.validate().is_err() || target.id != id) {
        return Err(InventoryError::Invalid);
    }
    let mut held = acquire(path)?;
    let result = (|| {
        held.read()?;
        write_snapshot(&mut held, false, action, id, Some(target), expected)
    })();
    let closed = held.close();
    match result {
        Ok(snapshot) => {
            if closed.is_err() {
                Err(InventoryError::CommitUnknown)
            } else {
                Ok(snapshot)
            }
        }
        Err(error) => Err(error),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::inventory::{decode_target, list, mutate};
    use std::process::Command;
    use tempfile::TempDir;

    const TARGET_JSON: &str = r#"{"id":"alpha","kind":"ExistingServer","ssh":{"host":"example.com","port":22,"user":"root"},"credentialRef":"cred_demo","privilege":{"mode":"effective-root"}}"#;

    fn state_path() -> (TempDir, PathBuf) {
        let temp = tempfile::tempdir().unwrap();
        let base = std::fs::canonicalize(temp.path()).unwrap();
        let path = base.join("state");
        (temp, path)
    }

    fn example_target() -> Target {
        decode_target(TARGET_JSON.as_bytes()).unwrap()
    }

    #[test]
    fn transaction_failure_confirmation() {
        let cases = [
            (
                "rollback-confirmed",
                StorageFaults {
                    before_commit: true,
                    ..Default::default()
                },
                InventoryError::Storage,
                0,
            ),
            (
                "rollback-unconfirmed",
                StorageFaults {
                    before_commit: true,
                    rollback: true,
                    ..Default::default()
                },
                InventoryError::CommitUnknown,
                0,
            ),
            (
                "close-unconfirmed-after-write",
                StorageFaults {
                    before_commit: true,
                    close: true,
                    ..Default::default()
                },
                InventoryError::CommitUnknown,
                0,
            ),
            (
                "commit-unconfirmed",
                StorageFaults {
                    commit: true,
                    ..Default::default()
                },
                InventoryError::CommitUnknown,
                1,
            ),
            (
                "close-unconfirmed-after-commit",
                StorageFaults {
                    close: true,
                    ..Default::default()
                },
                InventoryError::CommitUnknown,
                1,
            ),
        ];
        for (name, fault, want, generation) in cases {
            let (_temp, path) = state_path();
            init(&path).unwrap();
            let a = example_target();
            let id = a.id.clone();
            let mut held = acquire(&path).unwrap();
            held.faults = Some(fault);
            let result = write_snapshot(&mut held, false, "add", &id, Some(a), 0);
            assert_eq!(held.close().unwrap(), (), "{name}");
            assert_eq!(result.unwrap_err(), want, "{name}");
            let snapshot = list(&path).unwrap();
            assert_eq!(snapshot.generation, generation, "{name}");
        }
    }

    #[test]
    fn cas_helper_process() {
        if std::env::var("EASYNET_INVENTORY_CAS_HELPER").as_deref() != Ok("1") {
            return;
        }
        let path = PathBuf::from(std::env::var("EASYNET_INVENTORY_CAS_PATH").unwrap());
        let target = example_target();
        let id = target.id.clone();
        match mutate(&path, "add", &id, target, 0) {
            Ok(_) => std::process::exit(0),
            Err(InventoryError::Conflict) => std::process::exit(3),
            Err(_) => std::process::exit(4),
        }
    }

    #[test]
    fn independent_process_cas() {
        let (_temp, path) = state_path();
        init(&path).unwrap();
        let exe = std::env::current_exe().unwrap();
        let mut children = Vec::new();
        for _ in 0..2 {
            children.push(
                Command::new(&exe)
                    .arg("--exact")
                    .arg("inventory::store::tests::cas_helper_process")
                    .arg("--nocapture")
                    .env("EASYNET_INVENTORY_CAS_HELPER", "1")
                    .env("EASYNET_INVENTORY_CAS_PATH", &path)
                    .spawn()
                    .unwrap(),
            );
        }
        let mut success = 0;
        let mut conflict = 0;
        for child in children {
            let status = child.wait_with_output().unwrap().status;
            if status.success() {
                success += 1;
            } else if status.code() == Some(3) {
                conflict += 1;
            } else {
                panic!("CAS helper unexpected status: {status:?}");
            }
        }
        assert_eq!(success, 1, "CAS winners");
        assert_eq!(conflict, 1, "CAS conflicts");
        let snapshot = list(&path).unwrap();
        assert_eq!(snapshot.generation, 1);
        assert_eq!(snapshot.targets.len(), 1);
    }
}
