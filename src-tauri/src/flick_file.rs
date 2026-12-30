//! Files that keep a capture together with its annotations.

use std::{
    ffi::OsStr,
    fs,
    io::{Cursor, Read, Write},
    path::{Path, PathBuf},
    sync::{Mutex, PoisonError},
};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager, Url};
use zip::{read::ZipFile, result::ZipError, write::SimpleFileOptions, ZipArchive, ZipWriter};

use crate::{
    capture, editor, history,
    library::{self, LibraryError, Mode, Record},
    settings,
    store::Store,
    thumbnails,
};

/// Grows when an older Flick can no longer read the file.
/// Since 2, the size of an annotation can be between two steps.
pub const VERSION: u32 = 2;

const ABOUT: &str = "flick.json";
const ORIGINAL: &str = "original.png";
const DOCUMENT: &str = "document.json";
const EDITED: &str = "edited.png";
const PARTS: [&str; 4] = [ABOUT, ORIGINAL, DOCUMENT, EDITED];
/// A larger part does not come from Flick, and could fill the memory.
const LARGEST_PART: u64 = 1 << 30;
/// The end of the year 9999, in milliseconds since 1970. The page cannot show
/// every number as a date.
const LATEST: i64 = 253_402_300_799_999;
/// More pixels per point than any display has.
const LARGEST_SCALE: f64 = 10.0;

#[derive(Debug, thiserror::Error)]
pub enum FileError {
    #[error("This is not a Flick file, or it is damaged.")]
    Damaged,
    #[error("This file needs a newer version of Flick.")]
    Newer,
    #[error("The file could not be read or written: {0}")]
    Io(#[from] std::io::Error),
    #[error(transparent)]
    Library(#[from] LibraryError),
    #[error(transparent)]
    App(#[from] tauri::Error),
}

impl From<ZipError> for FileError {
    fn from(error: ZipError) -> Self {
        match error {
            ZipError::Io(error) => FileError::Io(error),
            _ => FileError::Damaged,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct About {
    pub version: u32,
    pub taken_at: i64,
    pub mode: Mode,
    pub scale: f64,
    pub redacted: bool,
}

#[derive(Debug, PartialEq)]
pub struct Contents {
    pub about: About,
    pub original: Vec<u8>,
    /// The document of the editor and the picture it leads to.
    pub edit: Option<(String, Vec<u8>)>,
}

fn pack(contents: &Contents) -> Result<Vec<u8>, FileError> {
    let about = serde_json::to_vec(&contents.about).map_err(|_| FileError::Damaged)?;
    let mut parts = vec![(ABOUT, about.as_slice()), (ORIGINAL, &contents.original)];
    if let Some((document, edited)) = &contents.edit {
        parts.push((DOCUMENT, document.as_bytes()));
        parts.push((EDITED, edited));
    }
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    for (name, bytes) in parts {
        // PNG is already small, so nothing is compressed again.
        zip.start_file(name, SimpleFileOptions::default().large_file(true))?;
        zip.write_all(bytes)?;
    }
    Ok(zip.finish()?.into_inner())
}

/// Reads only the four parts it knows, and writes nothing to the disk.
fn unpack(bytes: &[u8]) -> Result<Contents, FileError> {
    let mut zip = ZipArchive::new(Cursor::new(bytes))?;
    let about = read(zip.by_name(ABOUT)?)?;
    check_version(&about)?;
    // Flick writes no other parts, so another name or a path is a bad sign.
    for name in zip.file_names() {
        if !PARTS.contains(&name?.as_ref()) {
            return Err(FileError::Damaged);
        }
    }
    let about: About = serde_json::from_slice(&about).map_err(|_| FileError::Damaged)?;
    let has_a_scale = (1.0..=LARGEST_SCALE).contains(&about.scale);
    if !has_a_scale || !(0..=LATEST).contains(&about.taken_at) {
        return Err(FileError::Damaged);
    }
    let original = read(zip.by_name(ORIGINAL)?)?;
    let edit = match zip.by_name(DOCUMENT) {
        Ok(document) => Some(read(document)?),
        Err(ZipError::FileNotFound) => None,
        Err(error) => return Err(error.into()),
    };
    let edit = match edit {
        Some(document) => {
            let document = String::from_utf8(document).map_err(|_| FileError::Damaged)?;
            Some((document, read(zip.by_name(EDITED)?)?))
        }
        None => None,
    };
    Ok(Contents {
        about,
        original,
        edit,
    })
}

/// A newer file can have other fields, so the version is read on its own.
fn check_version(about: &[u8]) -> Result<(), FileError> {
    #[derive(Deserialize)]
    struct Versioned {
        version: u32,
    }
    let about: Versioned = serde_json::from_slice(about).map_err(|_| FileError::Damaged)?;
    if about.version > VERSION {
        return Err(FileError::Newer);
    }
    Ok(())
}

fn read(part: ZipFile<impl Read>) -> Result<Vec<u8>, FileError> {
    let size = part.size();
    if size > LARGEST_PART {
        return Err(FileError::Damaged);
    }
    let mut bytes = Vec::new();
    // A part whose checksum is wrong fails here.
    part.take(LARGEST_PART)
        .read_to_end(&mut bytes)
        .map_err(|_| FileError::Damaged)?;
    Ok(bytes)
}

fn save(app: &AppHandle, id: i64, path: &Path) -> Result<(), FileError> {
    let bytes = pack(&library::of(app)?.contents(id)?)?;
    let folder = path.parent().unwrap_or(Path::new("/"));
    let name = path.file_name().and_then(OsStr::to_str);
    library::write(folder, name.unwrap_or("Capture.flick"), &bytes)?;
    Ok(())
}

fn open(app: &AppHandle, path: &Path) -> Result<Record, FileError> {
    let contents = unpack(&fs::read(path)?)?;
    let kept = settings::current(app).keep_history;
    let record = library::of(app)?.import(&contents, capture::now(), kept)?;
    history::changed(app);
    Ok(record)
}

#[tauri::command(async)]
pub fn save_flick_file(app: AppHandle, id: i64, path: PathBuf) -> Result<(), String> {
    save(&app, id, &path).map_err(|e| e.to_string())
}

/// Adds the capture to the library and opens it in the editor.
async fn open_in_editor(app: AppHandle, path: PathBuf) -> Result<(), String> {
    let record = open(&app, &path).map_err(|e| e.to_string())?;
    editor::open_editor(app, record.id).await
}

/// Files that Finder sent before Flick was ready.
#[derive(Default)]
pub struct Waiting(Mutex<Vec<PathBuf>>);

/// Opens the files that a person double-clicked. When that also starts Flick,
/// they arrive before the library is open, so they wait for `open_waiting`.
pub fn open_urls(app: &AppHandle, urls: &[Url]) {
    let files = urls.iter().filter_map(|url| url.to_file_path().ok());
    let waiting = app.state::<Waiting>();
    waiting
        .0
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .extend(files);
    if app.try_state::<Store>().is_some() {
        open_waiting(app);
    }
}

pub fn open_waiting(app: &AppHandle) {
    let waiting = app.state::<Waiting>();
    let files = std::mem::take(&mut *waiting.0.lock().unwrap_or_else(PoisonError::into_inner));
    open_all(app, files);
}

/// Opens each file in its own editor.
pub fn open_all(app: &AppHandle, files: Vec<PathBuf>) {
    for file in files {
        let app = app.clone();
        tauri::async_runtime::spawn(async move {
            if let Err(error) = open_in_editor(app.clone(), file).await {
                thumbnails::show_notice(&app, error);
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn contents() -> Contents {
        Contents {
            about: About {
                version: VERSION,
                taken_at: 1000,
                mode: Mode::Window,
                scale: 2.0,
                redacted: true,
            },
            original: vec![1, 2, 3],
            edit: Some(("{\"a\":1}".to_owned(), vec![4, 5])),
        }
    }

    fn zip_of(parts: &[(&str, &[u8])]) -> Vec<u8> {
        let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
        for (name, bytes) in parts {
            zip.start_file(*name, SimpleFileOptions::default()).unwrap();
            zip.write_all(bytes).unwrap();
        }
        zip.finish().unwrap().into_inner()
    }

    #[test]
    fn a_file_gives_back_what_was_saved() {
        let edited = contents();
        assert_eq!(unpack(&pack(&edited).unwrap()).unwrap(), edited);
        let plain = Contents {
            edit: None,
            ..contents()
        };
        assert_eq!(unpack(&pack(&plain).unwrap()).unwrap(), plain);
    }

    #[test]
    fn a_damaged_file_is_refused() {
        let good = pack(&contents()).unwrap();
        let mut changed = good.clone();
        // The original starts right after its name.
        let name = ORIGINAL.as_bytes();
        let at = good.windows(name.len()).position(|part| part == name);
        let data = good.windows(3).position(|part| part == [1, 2, 3]);
        assert!(at < data);
        changed[data.unwrap()] = 9;
        for bytes in [&b"no zip"[..], &good[..good.len() / 2], &changed] {
            assert!(matches!(unpack(bytes), Err(FileError::Damaged)));
        }
        for (scale, taken_at) in [(0.0, 1000), (1e9, 1000), (2.0, -1), (2.0, LATEST + 1)] {
            let mut wrong = contents();
            wrong.about.scale = scale;
            wrong.about.taken_at = taken_at;
            let wrong = unpack(&pack(&wrong).unwrap());
            assert!(
                matches!(wrong, Err(FileError::Damaged)),
                "{scale} {taken_at}"
            );
        }
    }

    #[test]
    fn a_newer_file_is_refused_even_if_its_fields_changed() {
        let about = format!(r#"{{"version":{},"other":true}}"#, VERSION + 1);
        let bytes = zip_of(&[(ABOUT, about.as_bytes())]);
        assert!(matches!(unpack(&bytes), Err(FileError::Newer)));
    }

    #[test]
    fn a_file_from_the_first_version_still_opens() {
        let mut old = contents();
        old.about.version = 1;
        assert_eq!(unpack(&pack(&old).unwrap()).unwrap(), old);
    }

    #[test]
    fn a_path_outside_the_file_is_refused() {
        let about = serde_json::to_vec(&contents().about).unwrap();
        let parts = [(ABOUT, about.as_slice()), (ORIGINAL, &[1])];
        assert!(unpack(&zip_of(&parts)).is_ok());
        for path in ["../../evil", "/etc/evil", "folder/original.png"] {
            let mut parts = parts.to_vec();
            parts.push((path, b"x"));
            assert!(
                matches!(unpack(&zip_of(&parts)), Err(FileError::Damaged)),
                "{path}"
            );
        }
    }
}
