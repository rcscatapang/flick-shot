//! The captures that Flick keeps: one row and one folder of images for each.

use std::{
    fs, io,
    path::{Path, PathBuf},
};

use rusqlite::{params, OptionalExtension, Params, Row};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

use crate::{
    capture::Capture,
    flick_file::{self, About, Contents},
    geometry::PixelRect,
    picture::{Format, Picture, PictureError},
    store::{Store, StoreError, CAPTURES},
};

const ORIGINAL: &str = "original.png";
const EDITED: &str = "edited.png";
const DOCUMENT: &str = "document.json";
/// The longer side of the small copy for lists, in pixels.
const PREVIEW_SIZE: usize = 600;
/// A picture that is this many times as high as it is wide shows only its top in
/// lists. The whole of it would be a thin line.
const TALL: usize = 3;
const COLUMNS: &str = "id, taken_at, mode, width, height, scale, version, redacted, kept";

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
    Scrolling,
}

impl Mode {
    fn name(self) -> &'static str {
        match self {
            Mode::Area => "area",
            Mode::Window => "window",
            Mode::Fullscreen => "fullscreen",
            Mode::Scrolling => "scrolling",
        }
    }

    fn from_name(name: &str) -> Option<Mode> {
        [Mode::Area, Mode::Window, Mode::Fullscreen, Mode::Scrolling]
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
    /// Whether history holds it. Otherwise it goes when nothing shows it.
    #[serde(skip)]
    pub kept: bool,
}

/// How a new capture gets into the library. Times are milliseconds since 1970.
#[derive(Clone, Copy)]
pub struct Entry {
    pub taken_at: i64,
    pub added_at: i64,
    pub kept: bool,
}

/// The file that Flick saved right after a capture.
#[derive(Clone, Debug, PartialEq)]
pub struct SavedFile {
    pub path: PathBuf,
    /// Milliseconds since 1970. Another time means that someone changed it.
    pub modified: i64,
}

pub struct Library<'a> {
    store: &'a Store,
    folder: PathBuf,
}

/// The library in the app's data folder.
pub fn of(app: &AppHandle) -> Result<Library<'_>, tauri::Error> {
    let folder = app.path().app_data_dir()?.join(CAPTURES);
    Ok(Library::new(app.state::<Store>().inner(), folder))
}

/// Runs `action` on the library and turns its error into a message.
pub fn with<T>(
    app: &AppHandle,
    action: impl FnOnce(&Library) -> Result<T, LibraryError>,
) -> Result<T, String> {
    let library = of(app).map_err(|e| e.to_string())?;
    action(&library).map_err(|e| e.to_string())
}

pub fn find(app: &AppHandle, id: i64) -> Result<Record, String> {
    with(app, |library| library.find(id))
}

/// The image as a person last saw it.
pub fn picture(app: &AppHandle, id: i64) -> Result<Picture, String> {
    with(app, |library| library.picture(id))
}

impl<'a> Library<'a> {
    pub fn new(store: &'a Store, folder: PathBuf) -> Self {
        Library { store, folder }
    }

    pub fn add(&self, capture: &Capture, entry: Entry) -> Result<Record, LibraryError> {
        let png = capture.picture.encode(Format::Png, capture.scale)?;
        let (width, height) = capture.picture.size();
        let (width, height) = (width as u32, height as u32);
        let connection = self.store.connection();
        connection.execute(
            "INSERT INTO captures (taken_at, added_at, kept, mode, width, height, scale)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                entry.taken_at,
                entry.added_at,
                entry.kept,
                capture.mode.name(),
                width,
                height,
                capture.scale
            ],
        )?;
        let id = connection.last_insert_rowid();
        drop(connection);
        if let Err(error) = write(&self.path(id), ORIGINAL, &png) {
            self.delete(id)?;
            return Err(error.into());
        }
        // The pixels are in memory here. Reading them from the file again would
        // make the thumbnail wait. Without a preview, `preview_png` makes one.
        if let Err(error) = self.write_preview(id, 0, &capture.picture) {
            eprintln!("could not store the preview: {error}");
        }
        self.find(id)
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

    /// From newest to oldest.
    pub fn list(&self) -> Result<Vec<Record>, LibraryError> {
        let connection = self.store.connection();
        let mut query =
            connection.prepare(&format!("SELECT {COLUMNS} FROM captures ORDER BY id DESC"))?;
        let records = query.query_map([], read_record)?;
        Ok(records.collect::<Result<_, _>>()?)
    }

    pub fn saved_file(&self, id: i64) -> Result<Option<SavedFile>, LibraryError> {
        let (path, modified): (Option<String>, Option<i64>) = self
            .store
            .connection()
            .query_row(
                "SELECT saved_path, saved_modified FROM captures WHERE id = ?1",
                [id],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()?
            .ok_or(LibraryError::Gone)?;
        Ok(path.zip(modified).map(|(path, modified)| SavedFile {
            path: PathBuf::from(path),
            modified,
        }))
    }

    pub fn remember_saved_file(&self, id: i64, file: &SavedFile) -> Result<(), LibraryError> {
        self.store.connection().execute(
            "UPDATE captures SET saved_path = ?2, saved_modified = ?3 WHERE id = ?1",
            params![id, file.path.to_string_lossy(), file.modified],
        )?;
        Ok(())
    }

    pub fn added_before(&self, limit: i64) -> Result<Vec<i64>, LibraryError> {
        self.ids("SELECT id FROM captures WHERE added_at < ?1", [limit])
    }

    pub fn not_kept(&self) -> Result<Vec<i64>, LibraryError> {
        self.ids("SELECT id FROM captures WHERE kept = 0", [])
    }

    fn ids(&self, query: &str, limits: impl Params) -> Result<Vec<i64>, LibraryError> {
        let connection = self.store.connection();
        let mut query = connection.prepare(query)?;
        let ids = query.query_map(limits, |row| row.get(0))?;
        Ok(ids.collect::<Result<_, _>>()?)
    }

    /// A small PNG of the image. It is stored, because reading a large capture
    /// for each row of a list is slow.
    pub fn preview_png(&self, id: i64) -> Result<Vec<u8>, LibraryError> {
        let record = self.find(id)?;
        let name = preview_name(record.version);
        match fs::read(self.path(id).join(&name)) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            png => return Ok(png?),
        }
        self.write_preview(id, record.version, &self.picture(id)?)
    }

    fn write_preview(
        &self,
        id: i64,
        version: u32,
        picture: &Picture,
    ) -> Result<Vec<u8>, LibraryError> {
        let (width, height) = picture.size();
        let shown = if height > TALL * width {
            picture.crop(PixelRect {
                x: 0,
                y: 0,
                width,
                height: (width * 3).div_ceil(4),
            })?
        } else {
            picture.clone()
        };
        let png = shown.fit(PREVIEW_SIZE)?.encode(Format::Png, 1.0)?;
        write(&self.path(id), &preview_name(version), &png)?;
        Ok(png)
    }

    /// The image as a person last saw it.
    pub fn picture(&self, id: i64) -> Result<Picture, LibraryError> {
        Ok(Picture::decode(&self.picture_png(id)?)?)
    }

    /// The bytes of the same image.
    pub fn picture_png(&self, id: i64) -> Result<Vec<u8>, LibraryError> {
        match fs::read(self.path(id).join(EDITED)) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => self.original_png(id),
            png => Ok(png?),
        }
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
        self.write_preview(id, record.version + 1, picture)?;
        let (width, height) = picture.size();
        self.store.connection().execute(
            "UPDATE captures
             SET width = ?2, height = ?3, redacted = ?4, version = version + 1
             WHERE id = ?1",
            params![id, width as u32, height as u32, redacted],
        )?;
        match fs::remove_file(folder.join(preview_name(record.version))) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error.into()),
            _ => {}
        }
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
    pub fn import(
        &self,
        contents: &Contents,
        added_at: i64,
        kept: bool,
    ) -> Result<Record, LibraryError> {
        let About {
            taken_at,
            mode,
            scale,
            redacted,
            ..
        } = contents.about;
        let capture = Capture {
            picture: Picture::decode_foreign(&contents.original)?,
            scale,
            mode,
        };
        let edit = match &contents.edit {
            Some((document, edited)) => Some((document, Picture::decode_foreign(edited)?)),
            None => None,
        };
        let record = self.add(
            &capture,
            Entry {
                taken_at,
                added_at,
                kept,
            },
        )?;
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

fn preview_name(version: u32) -> String {
    format!("preview-{version}.png")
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
        kept: row.get("kept")?,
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

    fn entry(added_at: i64) -> Entry {
        Entry {
            taken_at: 500,
            added_at,
            kept: true,
        }
    }

    #[test]
    fn age_counts_from_when_a_capture_was_added() {
        let folder = tempfile::tempdir().unwrap();
        let store = Store::open(folder.path()).unwrap();
        let library = Library::new(&store, folder.path().join(CAPTURES));
        let old = library.add(&capture(), entry(1000)).unwrap().id;
        let new = library.add(&capture(), entry(2000)).unwrap().id;
        assert_eq!(library.added_before(2000).unwrap(), [old]);
        assert_eq!(library.not_kept().unwrap(), Vec::<i64>::new());
        let ids: Vec<_> = library.list().unwrap().iter().map(|r| r.id).collect();
        assert_eq!(ids, [new, old]);
    }

    #[test]
    fn an_imported_capture_is_a_new_one_with_the_same_contents() {
        let folder = tempfile::tempdir().unwrap();
        let store = Store::open(folder.path()).unwrap();
        let library = Library::new(&store, folder.path().join(CAPTURES));
        let id = library.add(&capture(), entry(1000)).unwrap().id;
        let edited = picture_of(1, 1, &[7, 7, 7, 255]);
        library.save_edit(id, "{}", &edited, true).unwrap();
        let contents = library.contents(id).unwrap();

        let copy = library.import(&contents, 5000, true).unwrap();
        assert_ne!(copy.id, id);
        assert!(copy.redacted);
        assert_eq!(copy.taken_at, 500);
        assert_eq!(library.added_before(5000).unwrap(), [id]);
        assert_eq!(library.contents(copy.id).unwrap(), contents);
    }

    #[test]
    fn a_preview_follows_an_edit() {
        let folder = tempfile::tempdir().unwrap();
        let store = Store::open(folder.path()).unwrap();
        let library = Library::new(&store, folder.path().join(CAPTURES));
        let id = library.add(&capture(), entry(1000)).unwrap().id;
        let before = library.preview_png(id).unwrap();
        assert_eq!(library.preview_png(id).unwrap(), before);
        let edited = picture_of(1, 1, &[7, 7, 7, 255]);
        library.save_edit(id, "{}", &edited, true).unwrap();
        let after = Picture::decode(&library.preview_png(id).unwrap()).unwrap();
        assert_eq!(pixels_of(&after), [7, 7, 7, 255]);
        // The old preview can show what the edit redacted.
        assert!(!library.path(id).join(preview_name(0)).exists());
    }

    #[test]
    fn the_preview_of_a_long_page_is_its_top() {
        let folder = tempfile::tempdir().unwrap();
        let store = Store::open(folder.path()).unwrap();
        let library = Library::new(&store, folder.path().join(CAPTURES));
        let preview_of = |width: usize, height: usize| {
            // The first row is white, and the others are black.
            let mut pixels = [0, 0, 0, 255].repeat(width * height);
            pixels[..width * 4].fill(255);
            let long = Capture {
                picture: picture_of(width, height, &pixels),
                ..capture()
            };
            let id = library.add(&long, entry(1000)).unwrap().id;
            Picture::decode(&library.preview_png(id).unwrap()).unwrap()
        };
        let top = preview_of(4, 13);
        assert_eq!(top.size(), (4, 3));
        assert_eq!(pixels_of(&top)[..16], [255; 16]);
        assert_eq!(preview_of(4, 12).size(), (4, 12));
        assert_eq!(preview_of(1, 100).size(), (1, 1));
    }

    #[test]
    fn the_saved_file_of_a_capture_is_remembered() {
        let folder = tempfile::tempdir().unwrap();
        let store = Store::open(folder.path()).unwrap();
        let library = Library::new(&store, folder.path().join(CAPTURES));
        let id = library.add(&capture(), entry(1000)).unwrap().id;
        assert_eq!(library.saved_file(id).unwrap(), None);
        let file = SavedFile {
            path: "/a/b.png".into(),
            modified: 7,
        };
        library.remember_saved_file(id, &file).unwrap();
        assert_eq!(library.saved_file(id).unwrap(), Some(file));
    }

    #[test]
    fn a_capture_comes_back_with_the_same_pixels() {
        let folder = tempfile::tempdir().unwrap();
        let store = Store::open(folder.path()).unwrap();
        let library = Library::new(&store, folder.path().join(CAPTURES));
        let record = library.add(&capture(), entry(1000)).unwrap();
        assert_eq!(library.find(record.id).unwrap(), record);
        assert_eq!(pixels_of(&library.picture(record.id).unwrap()), PIXELS);
    }

    #[test]
    fn an_edit_replaces_the_picture_but_not_the_original() {
        let folder = tempfile::tempdir().unwrap();
        let store = Store::open(folder.path()).unwrap();
        let library = Library::new(&store, folder.path().join(CAPTURES));
        let id = library.add(&capture(), entry(1000)).unwrap().id;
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
        let library = Library::new(&store, folder.path().join(CAPTURES));
        let id = library.add(&capture(), entry(1000)).unwrap().id;
        let other = library.add(&capture(), entry(2000)).unwrap().id;
        library.delete(id).unwrap();
        library.delete(id).unwrap();
        assert!(matches!(library.find(id), Err(LibraryError::Gone)));
        assert!(!library.path(id).exists());
        assert!(library.picture(other).is_ok());
    }
}
