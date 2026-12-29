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
    flick_file::{self, About, Contents},
    picture::{Format, Picture, PictureError},
    store::{Store, StoreError},
};

const ORIGINAL: &str = "original.png";
const EDITED: &str = "edited.png";
const DOCUMENT: &str = "document.json";
const COLUMNS: &str = "id, taken_at, mode, width, height, scale, version, redacted";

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
    /// The size after an edit, in pixels.
    pub width: u32,
    pub height: u32,
    /// Pixels per point.
    pub scale: f64,
    /// Grows with each edit. It is 0 before the first.
    pub version: u32,
    /// The original still holds what a redaction hides.
    pub redacted: bool,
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
            version: 0,
            redacted: false,
        })
    }

    pub fn find(&self, id: i64) -> Result<Record, LibraryError> {
        self.store
            .connection()
            .query_row(
                &format!("SELECT {COLUMNS} FROM captures WHERE id = ?1"),
                [id],
                read_record,
            )
            .optional()?
            .ok_or(LibraryError::Gone)
    }

    /// The image as a person last saw it.
    pub fn picture(&self, id: i64) -> Result<Picture, LibraryError> {
        let png = match fs::read(self.path(id).join(EDITED)) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => self.original_png(id)?,
            png => png?,
        };
        Ok(Picture::decode(&png)?)
    }

    pub fn original_png(&self, id: i64) -> Result<Vec<u8>, LibraryError> {
        Ok(fs::read(self.path(id).join(ORIGINAL))?)
    }

    /// The JSON of the last edit, which the editor reads and writes.
    pub fn document(&self, id: i64) -> Result<Option<String>, LibraryError> {
        match fs::read_to_string(self.path(id).join(DOCUMENT)) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
            document => Ok(Some(document?)),
        }
    }

    /// The picture comes first. If this stops halfway, a redaction is already in
    /// what a person copies next.
    pub fn save_edit(
        &self,
        id: i64,
        document: &str,
        picture: &Picture,
        redacted: bool,
    ) -> Result<Record, LibraryError> {
        let record = self.find(id)?;
        let folder = self.path(id);
        write(&folder, EDITED, &picture.encode(Format::Png, record.scale)?)?;
        write(&folder, DOCUMENT, document.as_bytes())?;
        let (width, height) = picture.size();
        self.store.connection().execute(
            "UPDATE captures
             SET width = ?2, height = ?3, redacted = ?4, version = version + 1
             WHERE id = ?1",
            params![id, width as u32, height as u32, redacted],
        )?;
        self.find(id)
    }

    /// Everything about a capture, for a Flick file.
    pub fn contents(&self, id: i64) -> Result<Contents, LibraryError> {
        let record = self.find(id)?;
        let document = self.document(id)?;
        let edited = match &document {
            Some(_) => Some(fs::read(self.path(id).join(EDITED))?),
            None => None,
        };
        Ok(Contents {
            about: About {
                version: flick_file::VERSION,
                taken_at: record.taken_at,
                mode: record.mode,
                scale: record.scale,
                redacted: record.redacted,
            },
            original: self.original_png(id)?,
            edit: document.zip(edited),
        })
    }

    /// Adds the capture from a Flick file as a new one.
    pub fn import(&self, contents: &Contents) -> Result<Record, LibraryError> {
        let About {
            taken_at,
            mode,
            scale,
            redacted,
            ..
        } = contents.about;
        let capture = Capture {
            picture: Picture::decode(&contents.original)?,
            scale,
            mode,
        };
        let edit = match &contents.edit {
            Some((document, edited)) => Some((document, Picture::decode(edited)?)),
            None => None,
        };
        let record = self.add(&capture, taken_at)?;
        match edit {
            Some((document, picture)) => self.save_edit(record.id, document, &picture, redacted),
            None => Ok(record),
        }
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
        version: row.get("version")?,
        redacted: row.get("redacted")?,
    })
}

/// Replaces the file in one step, so that a crash never leaves half an image.
pub fn write(folder: &Path, name: &str, bytes: &[u8]) -> io::Result<()> {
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
    fn an_edit_replaces_the_picture_but_not_the_original() {
        let folder = tempfile::tempdir().unwrap();
        let store = Store::open(folder.path()).unwrap();
        let library = Library::new(&store, folder.path().join("captures"));
        let id = library.add(&capture(), 1000).unwrap().id;
        assert_eq!(library.document(id).unwrap(), None);

        let edited = picture_of(1, 1, &[7, 7, 7, 255]);
        let record = library.save_edit(id, "{}", &edited, true).unwrap();
        assert_eq!((record.width, record.height), (1, 1));
        assert_eq!((record.version, record.redacted), (1, true));
        assert_eq!(pixels_of(&library.picture(id).unwrap()), [7, 7, 7, 255]);
        assert_eq!(library.document(id).unwrap().as_deref(), Some("{}"));
        let original = Picture::decode(&library.original_png(id).unwrap()).unwrap();
        assert_eq!(pixels_of(&original), PIXELS);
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
