//! Transactional local metadata store.
//!
//! SQLite (`<state>/state.db`, mode 0600) owns small mutable registries such as
//! costs, access domains, cloud metadata and subscription indexes. Large or
//! sensitive payloads (profiles, encrypted secrets, backups, SSH keys) remain
//! dedicated files under `<state>/` with the documented permissions and secret
//! envelope. Legacy JSON files are imported once and removed.

use std::fs::{self, DirBuilder};
use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
use std::path::Path;
use std::time::Duration;

use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};
use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::state::{Dirs, StateError};

const DATABASE_FILE: &str = "state.db";
const SCHEMA: &str =
    "CREATE TABLE IF NOT EXISTS kv (key TEXT PRIMARY KEY, value TEXT NOT NULL) STRICT";

fn map_sql(error: rusqlite::Error) -> StateError {
    StateError::Store(error.to_string())
}

fn map_json(error: serde_json::Error) -> StateError {
    StateError::Store(format!("invalid stored JSON: {error}"))
}

fn query_value(conn: &Connection, key: &str) -> Result<Option<String>, StateError> {
    conn.query_row("SELECT value FROM kv WHERE key = ?1", params![key], |row| {
        row.get::<_, String>(0)
    })
    .optional()
    .map_err(map_sql)
}

pub struct Store {
    conn: Connection,
}

impl Store {
    pub fn open(dirs: &Dirs) -> Result<Self, StateError> {
        dirs.ensure_root()?;
        Self::open_root(&dirs.root)
    }

    pub fn open_root(root: &Path) -> Result<Self, StateError> {
        DirBuilder::new().recursive(true).mode(0o700).create(root)?;
        let path = root.join(DATABASE_FILE);
        if let Ok(meta) = fs::symlink_metadata(&path)
            && !meta.file_type().is_file()
        {
            return Err(StateError::Store(format!(
                "{} must be a regular file",
                path.display()
            )));
        }
        let existed = path.exists();
        let conn = Connection::open(&path).map_err(map_sql)?;
        conn.busy_timeout(Duration::from_secs(5)).map_err(map_sql)?;
        conn.execute_batch("PRAGMA synchronous = FULL;")
            .map_err(map_sql)?;
        conn.execute_batch(SCHEMA).map_err(map_sql)?;
        if !existed {
            fs::set_permissions(&path, fs::Permissions::from_mode(0o600))?;
        } else {
            let mode = fs::metadata(&path)?.permissions().mode();
            if mode & 0o077 != 0 {
                fs::set_permissions(&path, fs::Permissions::from_mode(0o600))?;
            }
        }
        Ok(Self { conn })
    }

    pub fn get<T: DeserializeOwned>(&self, key: &str) -> Result<Option<T>, StateError> {
        match query_value(&self.conn, key)? {
            Some(text) => serde_json::from_str(&text).map(Some).map_err(map_json),
            None => Ok(None),
        }
    }

    pub fn put<T: Serialize>(&self, key: &str, value: &T) -> Result<(), StateError> {
        let text = serde_json::to_string(value).map_err(map_json)?;
        self.conn
            .execute(
                "INSERT INTO kv (key, value) VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                params![key, text],
            )
            .map_err(map_sql)?;
        Ok(())
    }

    pub fn remove(&self, key: &str) -> Result<bool, StateError> {
        let rows = self
            .conn
            .execute("DELETE FROM kv WHERE key = ?1", params![key])
            .map_err(map_sql)?;
        Ok(rows > 0)
    }

    /// Atomic read-modify-write inside a `BEGIN IMMEDIATE` transaction. The
    /// closure returns the next value plus a caller result; if it returns an
    /// error (or serialization fails) the transaction rolls back.
    pub fn update<T, R>(
        &mut self,
        key: &str,
        action: impl FnOnce(Option<T>) -> Result<(T, R), String>,
    ) -> Result<R, StateError>
    where
        T: DeserializeOwned + Serialize,
    {
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(map_sql)?;
        let current = match query_tx(&tx, key)? {
            Some(text) => Some(serde_json::from_str::<T>(&text).map_err(map_json)?),
            None => None,
        };
        let (next, result) = action(current).map_err(StateError::Store)?;
        let text = serde_json::to_string(&next).map_err(map_json)?;
        tx.execute(
            "INSERT INTO kv (key, value) VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![key, text],
        )
        .map_err(map_sql)?;
        tx.commit().map_err(map_sql)?;
        Ok(result)
    }

    pub fn keys_with_prefix(&self, prefix: &str) -> Result<Vec<String>, StateError> {
        let mut statement = self
            .conn
            .prepare("SELECT key FROM kv WHERE key LIKE ?1 ESCAPE '\\' ORDER BY key")
            .map_err(map_sql)?;
        let escaped = prefix
            .replace('\\', "\\\\")
            .replace('%', "\\%")
            .replace('_', "\\_");
        let rows = statement
            .query_map(params![format!("{escaped}%")], |row| {
                row.get::<_, String>(0)
            })
            .map_err(map_sql)?;
        let mut keys = Vec::new();
        for row in rows {
            keys.push(row.map_err(map_sql)?);
        }
        Ok(keys)
    }

    /// Imports a pre-0.9 JSON file into the database once, then removes the
    /// legacy file after the database write succeeds.
    pub fn import_legacy<T>(&self, key: &str, legacy_path: &Path) -> Result<(), StateError>
    where
        T: DeserializeOwned + Serialize,
    {
        if self.get::<serde_json::Value>(key)?.is_some() {
            return Ok(());
        }
        let Ok(meta) = fs::symlink_metadata(legacy_path) else {
            return Ok(());
        };
        if !meta.file_type().is_file() || meta.file_type().is_symlink() {
            return Err(StateError::Store(format!(
                "legacy state path {} is unsafe",
                legacy_path.display()
            )));
        }
        let data = fs::read(legacy_path)?;
        let value: T = serde_json::from_slice(&data).map_err(map_json)?;
        self.put(key, &value)?;
        let _ = fs::remove_file(legacy_path);
        Ok(())
    }
}

fn query_tx(tx: &rusqlite::Transaction<'_>, key: &str) -> Result<Option<String>, StateError> {
    tx.query_row("SELECT value FROM kv WHERE key = ?1", params![key], |row| {
        row.get::<_, String>(0)
    })
    .optional()
    .map_err(map_sql)
}

pub fn ensure_private_store_file(path: &Path) -> Result<(), StateError> {
    if let Ok(meta) = fs::symlink_metadata(path)
        && (!meta.file_type().is_file() || meta.file_type().is_symlink())
    {
        return Err(StateError::Store(format!(
            "{} must be a regular file",
            path.display()
        )));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn transactions_are_atomic_and_permissions_are_private() {
        let temp = tempfile::tempdir().unwrap();
        let mut store = Store::open_root(temp.path()).unwrap();
        let result: Result<i32, StateError> = store.update("counter", |current: Option<i64>| {
            let next = current.unwrap_or(0) + 1;
            Ok((next, 0))
        });
        assert!(result.is_ok());
        assert_eq!(store.get::<i64>("counter").unwrap(), Some(1));
        assert_eq!(store.get::<i64>("missing").unwrap(), None);

        let failed: Result<(), StateError> = store.update("counter", |current: Option<i64>| {
            let next = current.unwrap_or(0) + 1;
            Err(format!("refuse {next}"))
        });
        assert!(failed.is_err());
        assert_eq!(store.get::<i64>("counter").unwrap(), Some(1));

        store.put("object", &json!({"a": 1})).unwrap();
        let keys = store.keys_with_prefix("obj").unwrap();
        assert_eq!(keys, vec!["object".to_string()]);
        assert!(store.remove("object").unwrap());
        assert!(!store.remove("object").unwrap());

        let mode = fs::metadata(temp.path().join(DATABASE_FILE))
            .unwrap()
            .permissions()
            .mode()
            & 0o777;
        assert_eq!(mode, 0o600);
    }

    #[test]
    fn imports_legacy_json_once() {
        let temp = tempfile::tempdir().unwrap();
        let legacy = temp.path().join("legacy.json");
        fs::write(&legacy, br#"{"value":7}"#).unwrap();
        let store = Store::open_root(temp.path()).unwrap();
        store
            .import_legacy::<serde_json::Value>("legacy", &legacy)
            .unwrap();
        assert!(!legacy.exists());
        assert_eq!(
            store.get::<serde_json::Value>("legacy").unwrap(),
            Some(json!({"value":7}))
        );
        fs::write(&legacy, br#"{"value":9}"#).unwrap();
        store
            .import_legacy::<serde_json::Value>("legacy", &legacy)
            .unwrap();
        assert_eq!(
            store.get::<serde_json::Value>("legacy").unwrap(),
            Some(json!({"value":7}))
        );
    }
}
