//! What Flick remembers between starts, in one SQLite file.

use std::{
    fs, io,
    path::Path,
    sync::{Mutex, MutexGuard, PoisonError},
};

use rusqlite::{params, Connection, ErrorCode, OptionalExtension};
use serde::{de::DeserializeOwned, Serialize};

const FILE: &str = "flick.db";
const SCHEMA: &str = "
    CREATE TABLE IF NOT EXISTS remembered (
        name TEXT PRIMARY KEY,
        value TEXT NOT NULL
    ) STRICT;
    CREATE TABLE IF NOT EXISTS captures (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        taken_at INTEGER NOT NULL,
        mode TEXT NOT NULL,
        width INTEGER NOT NULL,
        height INTEGER NOT NULL,
        scale REAL NOT NULL,
        version INTEGER NOT NULL DEFAULT 0,
        redacted INTEGER NOT NULL DEFAULT 0,
        added_at INTEGER NOT NULL,
        kept INTEGER NOT NULL
    ) STRICT;
";

#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    #[error("The database could not be used: {0}")]
    Database(#[from] rusqlite::Error),
    #[error("The app's folder could not be used: {0}")]
    Folder(#[from] io::Error),
    #[error("The value could not be saved: {0}")]
    Value(#[from] serde_json::Error),
}

pub struct Store(Mutex<Connection>);

impl Store {
    /// A damaged file is moved aside, so that it never keeps Flick from starting.
    pub fn open(folder: &Path) -> Result<Store, StoreError> {
        fs::create_dir_all(folder)?;
        let file = folder.join(FILE);
        match connect(&file) {
            Err(error) if is_damaged(&error) => {
                eprintln!("the database is damaged, starting with a new one: {error}");
                fs::rename(&file, folder.join("flick-damaged.db"))?;
                Ok(Store(Mutex::new(connect(&file)?)))
            }
            connection => Ok(Store(Mutex::new(connection?))),
        }
    }

    pub fn connection(&self) -> MutexGuard<'_, Connection> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `None` if nothing was saved, or if a different version wrote a value that
    /// this one cannot read.
    pub fn recall<T: DeserializeOwned>(&self, name: &str) -> Result<Option<T>, StoreError> {
        let value: Option<String> = self
            .connection()
            .query_row(
                "SELECT value FROM remembered WHERE name = ?1",
                [name],
                |row| row.get(0),
            )
            .optional()?;
        Ok(value.and_then(|value| {
            serde_json::from_str(&value)
                .inspect_err(|error| eprintln!("ignored the saved value of {name}: {error}"))
                .ok()
        }))
    }

    pub fn remember(&self, name: &str, value: &impl Serialize) -> Result<(), StoreError> {
        self.connection().execute(
            "INSERT INTO remembered (name, value) VALUES (?1, ?2)
             ON CONFLICT (name) DO UPDATE SET value = excluded.value",
            params![name, serde_json::to_string(value)?],
        )?;
        Ok(())
    }
}

fn connect(file: &Path) -> Result<Connection, rusqlite::Error> {
    let connection = Connection::open(file)?;
    connection.pragma_update(None, "journal_mode", "WAL")?;
    connection.execute_batch(SCHEMA)?;
    Ok(connection)
}

fn is_damaged(error: &rusqlite::Error) -> bool {
    matches!(
        error.sqlite_error_code(),
        Some(ErrorCode::NotADatabase | ErrorCode::DatabaseCorrupt)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_survive_a_restart() {
        let folder = tempfile::tempdir().unwrap();
        let store = Store::open(folder.path()).unwrap();
        store.remember("number", &1).unwrap();
        store.remember("number", &2).unwrap();
        drop(store);
        let store = Store::open(folder.path()).unwrap();
        assert_eq!(store.recall::<i32>("number").unwrap(), Some(2));
        assert_eq!(store.recall::<i32>("other").unwrap(), None);
    }

    #[test]
    fn a_value_of_another_shape_is_ignored() {
        let folder = tempfile::tempdir().unwrap();
        let store = Store::open(folder.path()).unwrap();
        store.remember("number", &"text").unwrap();
        assert_eq!(store.recall::<i32>("number").unwrap(), None);
    }

    #[test]
    fn a_damaged_file_is_kept_aside_and_replaced() {
        let folder = tempfile::tempdir().unwrap();
        fs::write(folder.path().join(FILE), "not a database".repeat(100)).unwrap();
        let store = Store::open(folder.path()).unwrap();
        store.remember("number", &1).unwrap();
        assert_eq!(store.recall::<i32>("number").unwrap(), Some(1));
        assert!(folder.path().join("flick-damaged.db").exists());
    }
}
