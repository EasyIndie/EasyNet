use std::collections::BTreeMap;
use std::fs;
use std::os::unix::ffi::OsStringExt;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};
#[cfg(target_os = "macos")]
use std::process::Command;

use easynet_core::inventory::{
    self, InventoryError, MAX_SNAPSHOT, Privilege, Snapshot, Ssh, Target, decode_target,
};
use rusqlite::{Connection, params};
use tempfile::TempDir;

const TARGET_JSON: &str = r#"{"id":"alpha","kind":"ExistingServer","ssh":{"host":"example.com","port":22,"user":"root"},"credentialRef":"cred_demo","privilege":{"mode":"effective-root"}}"#;

struct State {
    _temp: TempDir,
    base: PathBuf,
    path: PathBuf,
}

fn state_path() -> State {
    let temp = tempfile::tempdir().unwrap();
    let base = fs::canonicalize(temp.path()).unwrap();
    let path = base.join("state");
    State {
        _temp: temp,
        base,
        path,
    }
}

fn target(json: &str) -> Target {
    decode_target(json.as_bytes()).unwrap()
}

fn example_target() -> Target {
    target(TARGET_JSON)
}

#[derive(Debug, PartialEq, Eq)]
struct FileFact {
    mode: u32,
    size: u64,
    data: Vec<u8>,
}

fn facts(path: &Path) -> BTreeMap<String, FileFact> {
    let mut result = BTreeMap::new();
    for entry in fs::read_dir(path).unwrap() {
        let entry = entry.unwrap();
        let name = entry.file_name().into_string().unwrap();
        let metadata = entry.metadata().unwrap();
        let data = fs::read(entry.path()).unwrap();
        result.insert(
            name,
            FileFact {
                mode: metadata.permissions().mode() & 0o7777,
                size: metadata.len(),
                data,
            },
        );
    }
    result
}

fn edit_db(path: &Path, statement: &str, args: impl rusqlite::Params) {
    let db = Connection::open(path.join("inventory.db")).unwrap();
    db.execute_batch("PRAGMA writable_schema=ON").unwrap();
    db.execute(statement, args).unwrap();
}

#[test]
fn crud_reopen_and_read_purity() {
    let state = state_path();
    let initial = inventory::init(&state.path).unwrap();
    assert_eq!(initial.generation, 0);
    assert!(initial.targets.is_empty());
    let dir_meta = fs::metadata(&state.path).unwrap();
    assert_eq!(dir_meta.permissions().mode() & 0o777, 0o700);

    let a = example_target();
    let mut b = a.clone();
    b.id = "beta".to_string();
    b.credential_ref = "cred_other".to_string();
    inventory::mutate(&state.path, "add", &a.id, a.clone(), 0).unwrap();
    inventory::mutate(&state.path, "add", &b.id, b.clone(), 1).unwrap();
    let before = facts(&state.path);
    for _ in 0..3 {
        let snapshot = inventory::list(&state.path).unwrap();
        assert_eq!(snapshot.generation, 2);
        assert_eq!(snapshot.targets.len(), 2);
        assert_eq!(facts(&state.path), before, "reader changed files");
    }
    let mut updated = a.clone();
    updated.ssh.port = 2222;
    let snapshot = inventory::mutate(&state.path, "update", &a.id, updated.clone(), 2).unwrap();
    assert_eq!(snapshot.generation, 3);
    assert_eq!(snapshot.targets[0], updated);
    assert_eq!(snapshot.targets[1], b);

    let before = facts(&state.path);
    let refusals: [(&str, &str, Target, i64, InventoryError); 4] = [
        ("add", "alpha", updated.clone(), 3, InventoryError::Refused),
        (
            "remove",
            "missing",
            example_target(),
            3,
            InventoryError::Refused,
        ),
        (
            "update",
            "alpha",
            updated.clone(),
            3,
            InventoryError::Refused,
        ),
        (
            "remove",
            "alpha",
            example_target(),
            2,
            InventoryError::Conflict,
        ),
    ];
    for (action, id, target, generation, want) in refusals {
        assert_eq!(
            inventory::mutate(&state.path, action, id, target, generation).unwrap_err(),
            want
        );
        assert_eq!(
            facts(&state.path),
            before,
            "precommit refusal changed files"
        );
    }
    inventory::mutate(&state.path, "remove", "alpha", example_target(), 3).unwrap();
    let snapshot = inventory::list(&state.path).unwrap();
    assert_eq!(snapshot.generation, 4);
    assert_eq!(snapshot.targets, vec![b]);
    let before = facts(&state.path);
    assert_eq!(
        inventory::init(&state.path).unwrap_err(),
        InventoryError::Refused
    );
    assert_eq!(facts(&state.path), before, "reinit changed files");
}

#[test]
fn invalid_mutation_arguments_change_nothing() {
    let state = state_path();
    inventory::init(&state.path).unwrap();
    let a = example_target();
    let before = facts(&state.path);
    assert_eq!(
        inventory::mutate(&state.path, "add", "1bad", a.clone(), 0).unwrap_err(),
        InventoryError::Invalid
    );
    assert_eq!(
        inventory::mutate(&state.path, "add", "alpha", a.clone(), -1).unwrap_err(),
        InventoryError::Invalid
    );
    assert_eq!(
        inventory::mutate(&state.path, "add", "alpha", a.clone(), i64::MAX).unwrap_err(),
        InventoryError::Invalid
    );
    assert_eq!(
        inventory::mutate(&state.path, "rename", "alpha", a.clone(), 0).unwrap_err(),
        InventoryError::Invalid
    );
    let mut wrong = a.clone();
    wrong.id = "beta".to_string();
    assert_eq!(
        inventory::mutate(&state.path, "add", "alpha", wrong, 0).unwrap_err(),
        InventoryError::Invalid
    );
    assert_eq!(facts(&state.path), before);
}

#[test]
fn refuse_sidecars_modes_links_and_corruption() {
    for name in [
        "inventory.db-journal",
        "inventory.db-wal",
        "inventory.db-shm",
        "unexpected",
    ] {
        let state = state_path();
        inventory::init(&state.path).unwrap();
        fs::write(state.path.join(name), b"preserve").unwrap();
        let before = facts(&state.path);
        assert_eq!(
            inventory::list(&state.path).unwrap_err(),
            InventoryError::Recovery,
            "{name}"
        );
        assert_eq!(facts(&state.path), before, "recovery modified bytes");
    }
    for name in ["inventory.db", "inventory.lock"] {
        let state = state_path();
        inventory::init(&state.path).unwrap();
        let file = state.path.join(name);
        fs::set_permissions(&file, fs::Permissions::from_mode(0o644)).unwrap();
        let before = facts(&state.path);
        assert_eq!(
            inventory::list(&state.path).unwrap_err(),
            InventoryError::UnsafePath
        );
        assert_eq!(facts(&state.path), before, "mode repaired");

        let state = state_path();
        inventory::init(&state.path).unwrap();
        fs::hard_link(state.path.join(name), state.base.join("other")).unwrap();
        assert_eq!(
            inventory::list(&state.path).unwrap_err(),
            InventoryError::UnsafePath
        );
    }
    let state = state_path();
    inventory::init(&state.path).unwrap();
    symlink(&state.path, state.base.join("alias")).unwrap();
    assert_eq!(
        inventory::list(&state.base.join("alias")).unwrap_err(),
        InventoryError::UnsafePath
    );
    let state = state_path();
    inventory::init(&state.path).unwrap();
    fs::set_permissions(&state.path, fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(
        inventory::list(&state.path).unwrap_err(),
        InventoryError::UnsafePath
    );

    let state = state_path();
    inventory::init(&state.path).unwrap();
    let db = state.path.join("inventory.db");
    fs::write(&db, b"not sqlite").unwrap();
    let before = facts(&state.path);
    assert_eq!(
        inventory::list(&state.path).unwrap_err(),
        InventoryError::InvalidStore
    );
    assert_eq!(facts(&state.path), before, "corruption changed");

    let state = state_path();
    inventory::init(&state.path).unwrap();
    fs::remove_file(state.path.join("inventory.lock")).unwrap();
    assert_eq!(
        inventory::list(&state.path).unwrap_err(),
        InventoryError::UnsafePath
    );
    assert!(
        !state.path.join("inventory.lock").exists(),
        "reader created lock"
    );
}

#[test]
fn physical_schema_and_blob_refusal() {
    for variant in [
        "extra-schema",
        "noncanonical",
        "future-body",
        "header-mismatch",
        "text-blob",
    ] {
        let state = state_path();
        inventory::init(&state.path).unwrap();
        match variant {
            "extra-schema" => edit_db(&state.path, "CREATE TABLE extra(value TEXT) STRICT", []),
            "noncanonical" => edit_db(
                &state.path,
                "UPDATE inventory SET snapshot=?",
                params![b" {\"schemaVersion\":1,\"generation\":0,\"targets\":[]}"],
            ),
            "future-body" => edit_db(
                &state.path,
                "UPDATE inventory SET snapshot=?",
                params![b"{\"schemaVersion\":2,\"generation\":0,\"targets\":[]}"],
            ),
            "header-mismatch" => edit_db(&state.path, "UPDATE inventory SET generation=1", []),
            "text-blob" => {
                edit_db(
                    &state.path,
                    "UPDATE sqlite_schema SET sql=replace(sql,'snapshot BLOB','snapshot ANY') WHERE name='inventory'",
                    [],
                );
                edit_db(
                    &state.path,
                    "UPDATE inventory SET snapshot=?",
                    params!["{\"schemaVersion\":1,\"generation\":0,\"targets\":[]}"],
                );
                edit_db(
                    &state.path,
                    "UPDATE sqlite_schema SET sql=replace(sql,'snapshot ANY','snapshot BLOB') WHERE name='inventory'",
                    [],
                );
            }
            _ => unreachable!(),
        }
        let before = facts(&state.path);
        assert!(
            inventory::list(&state.path).is_err(),
            "invalid storage accepted: {variant}"
        );
        let a = example_target();
        let id = a.id.clone();
        assert!(
            inventory::mutate(&state.path, "add", &id, a, 0).is_err(),
            "writer bypassed diagnosis: {variant}"
        );
        assert_eq!(
            facts(&state.path),
            before,
            "invalid storage modified: {variant}"
        );
    }
}

#[cfg(target_os = "macos")]
struct AclGuard {
    path: PathBuf,
}

#[cfg(target_os = "macos")]
impl AclGuard {
    fn add(path: &Path, entry: &str) -> Self {
        let output = Command::new("/bin/chmod")
            .arg("+a")
            .arg(entry)
            .arg(path)
            .output()
            .unwrap();
        assert!(output.status.success(), "chmod ACL: {:?}", output);
        Self {
            path: path.to_path_buf(),
        }
    }
}

#[cfg(target_os = "macos")]
impl Drop for AclGuard {
    fn drop(&mut self) {
        let output = Command::new("/bin/chmod")
            .arg("-N")
            .arg(&self.path)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "remove owned fixture ACL: {:?}",
            output
        );
    }
}

#[cfg(target_os = "macos")]
#[test]
fn acl_refusal_and_deny_acceptance() {
    for object in ["", "inventory.db", "inventory.lock"] {
        let state = state_path();
        inventory::init(&state.path).unwrap();
        let file = if object.is_empty() {
            state.path.clone()
        } else {
            state.path.join(object)
        };
        let _acl = AclGuard::add(&file, "everyone allow read");
        let before = facts(&state.path);
        assert_eq!(
            inventory::list(&state.path).unwrap_err(),
            InventoryError::UnsafePath,
            "allow ACL accepted: {object}"
        );
        assert_eq!(facts(&state.path), before, "ACL state changed");
    }
    let state = state_path();
    inventory::init(&state.path).unwrap();
    let _ancestor_acl = AclGuard::add(&state.base, "everyone allow add_file");
    assert_eq!(
        inventory::list(&state.path).unwrap_err(),
        InventoryError::UnsafePath
    );

    let state = state_path();
    inventory::init(&state.path).unwrap();
    let _deny_acl = AclGuard::add(&state.path, "everyone deny delete");
    inventory::list(&state.path).unwrap();
}

#[test]
fn clean_path_refusal() {
    let state = state_path();
    let bad_relative = PathBuf::from("relative");
    assert_eq!(
        inventory::init(&bad_relative).unwrap_err(),
        InventoryError::UnsafePath
    );
    let bad_dotdot = PathBuf::from(format!("/private/tmp/../tmp/state-{}", std::process::id()));
    assert_eq!(
        inventory::init(&bad_dotdot).unwrap_err(),
        InventoryError::UnsafePath
    );
    let trailing = PathBuf::from(format!("{}/", state.path.display()));
    assert_eq!(
        inventory::init(&trailing).unwrap_err(),
        InventoryError::UnsafePath
    );
    let mut bytes = state.path.as_os_str().to_owned().into_vec();
    bytes.push(0);
    bytes.extend_from_slice(b"suffix");
    let with_nul = PathBuf::from(std::ffi::OsString::from_vec(bytes));
    assert_eq!(
        inventory::init(&with_nul).unwrap_err(),
        InventoryError::UnsafePath
    );
}

#[test]
fn bounded_blob() {
    let state = state_path();
    inventory::init(&state.path).unwrap();
    edit_db(
        &state.path,
        "UPDATE inventory SET snapshot=?",
        params![vec![b' '; MAX_SNAPSHOT + 1]],
    );
    let before = facts(&state.path);
    assert!(inventory::list(&state.path).is_err());
    assert_eq!(facts(&state.path), before, "changed bounded fixture");
}

#[test]
fn wal_header_without_sidecars_is_preserved() {
    let state = state_path();
    inventory::init(&state.path).unwrap();
    let db = Connection::open(state.path.join("inventory.db")).unwrap();
    db.execute_batch("PRAGMA journal_mode=WAL").unwrap();
    drop(db);
    let before = facts(&state.path);
    assert_eq!(
        before.len(),
        2,
        "fixture unexpectedly retained WAL sidecars"
    );
    let header = &before["inventory.db"].data;
    assert!(
        header.len() >= 20 && header[18] == 2 && header[19] == 2,
        "fixture not WAL"
    );
    assert_eq!(
        inventory::list(&state.path).unwrap_err(),
        InventoryError::Recovery
    );
    let a = example_target();
    let id = a.id.clone();
    assert_eq!(
        inventory::mutate(&state.path, "add", &id, a, 0).unwrap_err(),
        InventoryError::Recovery
    );
    assert_eq!(facts(&state.path), before, "WAL refusal touched state");
}

#[test]
fn file_symlink_and_empty_database_refusal() {
    for name in ["inventory.db", "inventory.lock"] {
        let state = state_path();
        inventory::init(&state.path).unwrap();
        let path = state.path.join(name);
        let destination = state.base.join("saved");
        fs::rename(&path, &destination).unwrap();
        symlink(&destination, &path).unwrap();
        assert_eq!(
            inventory::list(&state.path).unwrap_err(),
            InventoryError::UnsafePath
        );
    }
    let state = state_path();
    inventory::init(&state.path).unwrap();
    fs::OpenOptions::new()
        .write(true)
        .open(state.path.join("inventory.db"))
        .unwrap()
        .set_len(0)
        .unwrap();
    let before = facts(&state.path);
    assert_eq!(
        inventory::list(&state.path).unwrap_err(),
        InventoryError::InvalidStore
    );
    assert_eq!(facts(&state.path), before, "empty file repaired");
}

#[test]
fn target_limit_and_ordering() {
    let state = state_path();
    inventory::init(&state.path).unwrap();
    let a = example_target();
    for index in 0..128 {
        let id = format!("s{index:03}");
        let mut t = a.clone();
        t.id = id.clone();
        inventory::mutate(&state.path, "add", &id, t, index).unwrap();
    }
    let snapshot: Snapshot = inventory::list(&state.path).unwrap();
    assert_eq!(snapshot.generation, 128);
    assert_eq!(snapshot.targets.len(), 128);
    assert!(snapshot.targets.windows(2).all(|w| w[0].id < w[1].id));
    let mut extra = a;
    extra.id = "zzz".to_string();
    assert_eq!(
        inventory::mutate(&state.path, "add", "zzz", extra, 128).unwrap_err(),
        InventoryError::Refused
    );
    let _: Privilege = Privilege {
        mode: "effective-root".into(),
        sudo_policy: String::new(),
    };
    let _: Ssh = Ssh {
        host: "example.com".into(),
        port: 22,
        user: "root".into(),
    };
}
