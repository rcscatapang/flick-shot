//! What Flick remembers between starts, in one SQLite file.

use std::{
    fs, io,
    path::Path,
    sync::{Mutex, MutexGuard, PoisonError},
};

use rusqlite::{params, Connection, ErrorCode, OptionalExtension};
use serde::{de::DeserializeOwned, Serialize};

const FILE: &str = "flick.db";
/// The folder with the images of the captures, next to the database.
pub const CAPTURES: &str = "captures";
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
        kept INTEGER NOT NULL,
        saved_path TEXT,
        saved_modified INTEGER
    ) STRICT;
";
/// Columns that came after the first version of `captures`. A file from an older
/// Flick gets them when it opens.
const ADDED_COLUMNS: [(&str, &str); 6] = [
    ("version", "INTEGER NOT NULL DEFAULT 0"),
    ("redacted", "INTEGER NOT NULL DEFAULT 0"),
    ("added_at", "INTEGER NOT NULL DEFAULT 0"),
    ("kept", "INTEGER NOT NULL DEFAULT 1"),
    ("saved_path", "TEXT"),
    ("saved_modified", "INTEGER"),
];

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
    /// A damaged file is moved aside with its captures, so that it never keeps
    /// Flick from starting.
    pub fn open(folder: &Path) -> Result<Store, StoreError> {
        fs::create_dir_all(folder)?;
        let file = folder.join(FILE);
        match connect(&file) {
            Err(error) if is_damaged(&error) => {
                eprintln!("the database is damaged, starting with a new one: {error}");
                set_aside(folder)?;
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
    let mut connection = Connection::open(file)?;
    connection.pragma_update(None, "journal_mode", "WAL")?;
    connection.execute_batch(SCHEMA)?;
    add_missing_columns(&mut connection)?;
    Ok(connection)
}

fn add_missing_columns(connection: &mut Connection) -> Result<(), rusqlite::Error> {
    let transaction = connection.transaction()?;
    for (name, definition) in ADDED_COLUMNS {
        let exists: bool = transaction.query_row(
            "SELECT EXISTS (SELECT 1 FROM pragma_table_info('captures') WHERE name = ?1)",
            [name],
            |row| row.get(0),
        )?;
        if !exists {
            let add = format!("ALTER TABLE captures ADD COLUMN {name} {definition}");
            transaction.execute(&add, [])?;
        }
    }
    transaction.execute(
        "UPDATE captures SET added_at = taken_at WHERE added_at = 0",
        [],
    )?;
    transaction.commit()
}

/// Moves the database and its captures to a new folder. A new database counts
/// from 1 again, so old images in place would mix with the new captures. The
/// captures go first: if this stops halfway, the next start finishes it.
fn set_aside(folder: &Path) -> io::Result<()> {
    let mut number = 1;
    let aside = loop {
        let aside = folder.join(format!("damaged-{number}"));
        match fs::create_dir(&aside) {
            Ok(()) => break aside,
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => number += 1,
            Err(error) => return Err(error),
        }
    };
    for name in [CAPTURES, "flick.db-wal", "flick.db-shm", FILE] {
        match fs::rename(folder.join(name), aside.join(name)) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
            _ => {}
        }
    }
    Ok(())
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
    fn a_damaged_file_is_kept_aside_with_its_captures() {
        let folder = tempfile::tempdir().unwrap();
        // The second time, the first damaged file is still there.
        for number in 1..=2 {
            let image = folder.path().join(CAPTURES).join("1/original.png");
            fs::create_dir_all(image.parent().unwrap()).unwrap();
            fs::write(&image, [number]).unwrap();
            fs::write(folder.path().join(FILE), "not a database".repeat(100)).unwrap();

            let store = Store::open(folder.path()).unwrap();
            store.remember("number", &number).unwrap();
            assert_eq!(store.recall::<u8>("number").unwrap(), Some(number));
            // A new capture gets the id 1 again, so the old image must be gone.
            assert!(!image.exists());
            let aside = folder.path().join(format!("damaged-{number}"));
            assert!(aside.join(FILE).exists());
            let kept = fs::read(aside.join(CAPTURES).join("1/original.png")).unwrap();
            assert_eq!(kept, [number]);
        }
    }

    #[test]
    fn a_database_from_the_first_version_gets_the_new_columns() {
        let folder = tempfile::tempdir().unwrap();
        Connection::open(folder.path().join(FILE))
            .unwrap()
            .execute_batch(
                "CREATE TABLE captures (
                    id INTEGER PRIMARY KEY AUTOINCREMENT,
                    taken_at INTEGER NOT NULL,
                    mode TEXT NOT NULL,
                    width INTEGER NOT NULL,
                    height INTEGER NOT NULL,
                    scale REAL NOT NULL
                ) STRICT;
                INSERT INTO captures (taken_at, mode, width, height, scale)
                VALUES (1234, 'area', 2, 1, 2.0);",
            )
            .unwrap();
        // Opening it again changes nothing.
        for _ in 0..2 {
            let store = Store::open(folder.path()).unwrap();
            let row: (i64, i64, i64, i64) = store
                .connection()
                .query_row(
                    "SELECT version, redacted, added_at, kept FROM captures",
                    [],
                    |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
                )
                .unwrap();
            assert_eq!(row, (0, 0, 1234, 1));
        }
    }
}
