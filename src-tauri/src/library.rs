//! The captures that Flick keeps: one row and one folder of images for each.

use std::{
    fs, io,
    path::{Path, PathBuf},
};

use rusqlite::{params, OptionalExtension, Row};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

use crate::{
    capture::Capture,
    picture::{Format, Picture, PictureError},
    store::{Store, StoreError},
};

const ORIGINAL: &str = "original.png";

#[derive(Debug, thiserror::Error)]
pub enum LibraryError {
    #[error(transparent)]
    Store(#[from] StoreError),
    #[error(transparent)]
    Picture(#[from] PictureError),
    #[error("The capture could not be stored: {0}")]
    File(#[from] io::Error),
    #[error("This capture was deleted.")]
    Gone,
}

impl From<rusqlite::Error> for LibraryError {
    fn from(error: rusqlite::Error) -> Self {
        LibraryError::Store(error.into())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Mode {
    Area,
    Window,
    Fullscreen,
}

impl Mode {
    fn name(self) -> &'static str {
        match self {
            Mode::Area => "area",
            Mode::Window => "window",
            Mode::Fullscreen => "fullscreen",
        }
    }

    fn from_name(name: &str) -> Option<Mode> {
        [Mode::Area, Mode::Window, Mode::Fullscreen]
            .into_iter()
            .find(|mode| mode.name() == name)
    }
}

/// One stored capture. Every window refers to it by `id`.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Record {
    pub id: i64,
    /// Milliseconds since 1970.
    pub taken_at: i64,
    pub mode: Mode,
    /// In pixels.
    pub width: u32,
    pub height: u32,
    /// Pixels per point.
    pub scale: f64,
}

pub struct Library<'a> {
    store: &'a Store,
    folder: PathBuf,
}

/// The library in the app's data folder.
pub fn of(app: &AppHandle) -> Result<Library<'_>, tauri::Error> {
    let folder = app.path().app_data_dir()?.join("captures");
    Ok(Library::new(app.state::<Store>().inner(), folder))
}

impl<'a> Library<'a> {
    pub fn new(store: &'a Store, folder: PathBuf) -> Self {
        Library { store, folder }
    }

    pub fn add(&self, capture: &Capture, taken_at: i64) -> Result<Record, LibraryError> {
        let png = capture.picture.encode(Format::Png, capture.scale)?;
        let (width, height) = capture.picture.size();
        let (width, height) = (width as u32, height as u32);
        let connection = self.store.connection();
        connection.execute(
            "INSERT INTO captures (taken_at, mode, width, height, scale)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![taken_at, capture.mode.name(), width, height, capture.scale],
        )?;
        let id = connection.last_insert_rowid();
        drop(connection);
        if let Err(error) = write(&self.path(id), ORIGINAL, &png) {
            self.delete(id)?;
            return Err(error.into());
        }
        Ok(Record {
            id,
            taken_at,
            mode: capture.mode,
            width,
            height,
            scale: capture.scale,
        })
    }

    pub fn find(&self, id: i64) -> Result<Record, LibraryError> {
        self.store
            .connection()
            .query_row(
                "SELECT id, taken_at, mode, width, height, scale FROM captures WHERE id = ?1",
                [id],
                read_record,
            )
            .optional()?
            .ok_or(LibraryError::Gone)
    }

    /// The image as a person last saw it.
    pub fn picture(&self, id: i64) -> Result<Picture, LibraryError> {
        Ok(Picture::decode(&fs::read(self.path(id).join(ORIGINAL))?)?)
    }

    /// The files go first. If that stops halfway, the row is still there and
    /// deleting can run again.
    pub fn delete(&self, id: i64) -> Result<(), LibraryError> {
        match fs::remove_dir_all(self.path(id)) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error.into()),
            _ => {}
        }
        self.store
            .connection()
            .execute("DELETE FROM captures WHERE id = ?1", [id])?;
        Ok(())
    }

    fn path(&self, id: i64) -> PathBuf {
        self.folder.join(id.to_string())
    }
}

fn read_record(row: &Row) -> rusqlite::Result<Record> {
    let mode: String = row.get("mode")?;
    Ok(Record {
        id: row.get("id")?,
        taken_at: row.get("taken_at")?,
        mode: Mode::from_name(&mode).ok_or(rusqlite::Error::InvalidQuery)?,
        width: row.get("width")?,
        height: row.get("height")?,
        scale: row.get("scale")?,
    })
}

/// Replaces the file in one step, so that a crash never leaves half an image.
fn write(folder: &Path, name: &str, bytes: &[u8]) -> io::Result<()> {
    fs::create_dir_all(folder)?;
    let temporary = folder.join(format!("{name}.part"));
    fs::write(&temporary, bytes)?;
    fs::rename(temporary, folder.join(name))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::canvas::testing::{picture_of, pixels_of};

    const PIXELS: [u8; 8] = [10, 20, 30, 255, 40, 50, 60, 255];

    fn capture() -> Capture {
        Capture {
            picture: picture_of(2, 1, &PIXELS),
            scale: 2.0,
            mode: Mode::Window,
        }
    }

    #[test]
    fn a_capture_comes_back_with_the_same_pixels() {
        let folder = tempfile::tempdir().unwrap();
        let store = Store::open(folder.path()).unwrap();
        let library = Library::new(&store, folder.path().join("captures"));
        let record = library.add(&capture(), 1000).unwrap();
        assert_eq!(library.find(record.id).unwrap(), record);
        assert_eq!(pixels_of(&library.picture(record.id).unwrap()), PIXELS);
    }

    #[test]
    fn deleting_removes_the_images_and_can_run_twice() {
        let folder = tempfile::tempdir().unwrap();
        let store = Store::open(folder.path()).unwrap();
        let library = Library::new(&store, folder.path().join("captures"));
        let id = library.add(&capture(), 1000).unwrap().id;
        let other = library.add(&capture(), 2000).unwrap().id;
        library.delete(id).unwrap();
        library.delete(id).unwrap();
        assert!(matches!(library.find(id), Err(LibraryError::Gone)));
        assert!(!library.path(id).exists());
        assert!(library.picture(other).is_ok());
    }
}
