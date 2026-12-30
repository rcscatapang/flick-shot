//! Turns a picture into the bytes and files that leave Flick.

use std::{
    borrow::Cow,
    fs::{self, OpenOptions},
    io::{self, ErrorKind, Write},
    path::{Path, PathBuf},
    time::UNIX_EPOCH,
};

use objc2_app_kit::NSWorkspace;
use objc2_foundation::{ns_string, NSArray, NSDate, NSDateFormatter, NSLocale, NSURL};
use serde::Deserialize;
use tauri::AppHandle;

use crate::{
    canvas::Canvas,
    clipboard,
    geometry::PixelRect,
    library::{self, Library, LibraryError, Record, SavedFile},
    picture::{Format, Picture, PictureError},
    settings::{self, FileFormat, Settings},
    thumbnails,
};

#[derive(Debug, thiserror::Error)]
pub enum OutputError {
    #[error(transparent)]
    Picture(#[from] PictureError),
    #[error(transparent)]
    Library(#[from] LibraryError),
    // The reason comes first, because a long path can push it out of view.
    #[error("Flick could not save: {reason}. The folder is {}", folder.display())]
    Folder { folder: PathBuf, reason: io::Error },
    #[error("{reason}", reason = .0)]
    File(#[from] io::Error),
    #[error("Something else changed {}", .0.display())]
    Changed(PathBuf),
}

/// A stored capture on its way out of Flick.
pub struct Source {
    /// The file in the library. It is already the PNG that most people want.
    pub png: Vec<u8>,
    pub picture: Picture,
    /// Pixels per point.
    pub scale: f64,
    /// Whether the editor exports it with fewer pixels than it has.
    reduced: bool,
}

/// Ends the name of a file that has two pixels for each point.
const RETINA: &str = "@2x";

/// The part of a document that says how large the picture leaves the editor.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Export {
    output_scale: f64,
}

impl Source {
    pub fn of(library: &Library, record: &Record) -> Result<Source, LibraryError> {
        let png = library.picture_png(record.id)?;
        let document = library.document(record.id)?;
        Ok(Source {
            picture: Picture::decode(&png)?,
            png,
            scale: record.scale,
            reduced: document.is_some_and(|document| is_reduced(&document)),
        })
    }

    /// The clipboard always gets PNG, which every app reads and which keeps
    /// transparent corners.
    pub fn for_clipboard(&self, settings: &Settings) -> Result<Cow<'_, [u8]>, PictureError> {
        if !shrinks(self.scale, settings) && !settings.convert_to_srgb {
            return Ok(Cow::Borrowed(&self.png));
        }
        let (picture, scale) = prepare(&self.picture, self.scale, settings)?;
        Ok(Cow::Owned(picture.encode(Format::Png, scale)?))
    }

    fn for_file(&self, settings: &Settings) -> Result<(Cow<'_, [u8]>, &'static str), PictureError> {
        if settings.format == FileFormat::Png {
            return Ok((self.for_clipboard(settings)?, "png"));
        }
        let (picture, scale) = prepare(&self.picture, self.scale, settings)?;
        let quality = f64::from(settings.quality) / 100.0;
        // JPEG has no transparency, and transparent corners would turn black.
        let jpeg = on_white(&picture)?.encode(Format::Jpeg { quality }, scale)?;
        Ok((Cow::Owned(jpeg), "jpg"))
    }

    /// Writes the picture to `folder`, which must exist, and returns the new
    /// file.
    pub fn save(
        &self,
        settings: &Settings,
        folder: &Path,
        name: &str,
    ) -> Result<PathBuf, OutputError> {
        let (bytes, extension) = self.for_file(settings)?;
        let ending = self.ending(settings, extension);
        write_new(folder, name, &ending, &bytes).map_err(|reason| OutputError::Folder {
            folder: folder.to_owned(),
            reason,
        })
    }

    /// What comes after the name of a file.
    fn ending(&self, settings: &Settings, extension: &str) -> String {
        let is_retina = self.scale > 1.0 && !self.reduced && !shrinks(self.scale, settings);
        if is_retina {
            // Apps and websites read this as two pixels for each point.
            format!("{RETINA}.{extension}")
        } else {
            format!(".{extension}")
        }
    }

    /// Writes the picture over a file that Flick saved before. It keeps its
    /// format, and its name unless `@2x` became wrong. A file that someone else
    /// changed stays as it is.
    fn replace(&self, settings: &Settings, file: &SavedFile) -> Result<SavedFile, OutputError> {
        if saved_file(file.path.clone())? != *file {
            return Err(OutputError::Changed(file.path.clone()));
        }
        let is_jpeg = file.path.extension().is_some_and(|name| name == "jpg");
        let settings = Settings {
            format: if is_jpeg {
                FileFormat::Jpeg
            } else {
                FileFormat::Png
            },
            ..settings.clone()
        };
        let (bytes, extension) = self.for_file(&settings)?;
        let folder = file.path.parent().unwrap_or(Path::new("/"));
        let old_name = file.path.file_name().unwrap_or_default().to_string_lossy();
        let stem = file.path.file_stem().unwrap_or_default().to_string_lossy();
        let name = stem.strip_suffix(RETINA).unwrap_or(&stem);
        let ending = self.ending(&settings, extension);
        if old_name == format!("{name}{ending}") {
            library::write(folder, &old_name, &bytes)?;
            return Ok(saved_file(file.path.clone())?);
        }
        let path = write_new(folder, name, &ending, &bytes)?;
        fs::remove_file(&file.path)?;
        Ok(saved_file(path)?)
    }
}

/// Whether an edit leaves the editor with fewer pixels than it has.
fn is_reduced(document: &str) -> bool {
    match serde_json::from_str::<Export>(document) {
        Ok(export) => export.output_scale < 1.0,
        Err(error) => {
            eprintln!("could not read the size of an edit, so its file can be named {RETINA} by mistake: {error}");
            false
        }
    }
}

fn source(app: &AppHandle, id: i64) -> Result<(Source, Record), String> {
    library::with(app, |library| {
        let record = library.find(id)?;
        Ok((Source::of(library, &record)?, record))
    })
}

#[tauri::command(async)]
pub fn copy_capture(app: AppHandle, id: i64) -> Result<(), String> {
    let (source, _) = source(&app, id)?;
    let png = source
        .for_clipboard(&settings::current(&app))
        .map_err(|e| e.to_string())?;
    clipboard::copy_capture(&app, id, &png).map_err(|e| e.to_string())
}

/// Brings the clipboard and the saved file up to date after an edit. Otherwise
/// they keep showing what the edit hides.
pub fn update_copies(app: &AppHandle, id: i64) {
    if clipboard::has_capture(app, id) {
        if let Err(error) = copy_capture(app.clone(), id) {
            thumbnails::show_notice(
                app,
                format!("The clipboard still has the capture without your changes: {error}"),
            );
        }
    }
    if let Err(error) = update_saved_file(app, id) {
        thumbnails::show_notice(
            app,
            format!("The saved file still shows the capture without your changes: {error}"),
        );
    }
}

fn update_saved_file(app: &AppHandle, id: i64) -> Result<(), String> {
    let Some(file) = library::with(app, |library| library.saved_file(id))? else {
        return Ok(());
    };
    // It was moved or deleted.
    if !file.path.exists() {
        return Ok(());
    }
    let (source, _) = source(app, id)?;
    let file = source
        .replace(&settings::current(app), &file)
        .map_err(|e| e.to_string())?;
    library::with(app, |library| library.remember_saved_file(id, &file))
}

/// The file as it is now, to find out later whether someone changed it.
pub fn saved_file(path: PathBuf) -> io::Result<SavedFile> {
    let modified = fs::metadata(&path)?.modified()?;
    let since = modified.duration_since(UNIX_EPOCH).unwrap_or_default();
    Ok(SavedFile {
        path,
        modified: since.as_millis() as i64,
    })
}

/// Saves to the folder from the settings and returns the new file.
#[tauri::command(async)]
pub fn save_capture(app: AppHandle, id: i64) -> Result<PathBuf, String> {
    let folder = settings::save_folder(&app);
    save_to(&app, id, &folder)
}

/// Opens the folder of a file with the file selected.
#[tauri::command]
pub fn show_in_finder(path: PathBuf) -> Result<(), String> {
    const GONE: &str = "The file is no longer there.";
    // A person can move or delete the file after it was saved.
    if !path.exists() {
        return Err(GONE.to_owned());
    }
    let url = NSURL::from_file_path(&path).ok_or(GONE)?;
    NSWorkspace::sharedWorkspace()
        .activateFileViewerSelectingURLs(&NSArray::from_retained_slice(&[url]));
    Ok(())
}

pub fn save_to(app: &AppHandle, id: i64, folder: &Path) -> Result<PathBuf, String> {
    let (source, record) = source(app, id)?;
    source
        .save(&settings::current(app), folder, &file_name(record.taken_at))
        .map_err(|e| e.to_string())
}

fn shrinks(scale: f64, settings: &Settings) -> bool {
    settings.scale_to_1x && scale > 1.0
}

/// Applies the choices for size and color. Returns the picture and its pixels
/// per point.
fn prepare(
    picture: &Picture,
    scale: f64,
    settings: &Settings,
) -> Result<(Picture, f64), PictureError> {
    let shrink = shrinks(scale, settings);
    if !shrink && !settings.convert_to_srgb {
        return Ok((picture.clone(), scale));
    }
    let (width, height) = picture.size();
    let (width, height, scale) = if shrink {
        let points = |pixels: usize| ((pixels as f64 / scale).round() as usize).max(1);
        (points(width), points(height), 1.0)
    } else {
        (width, height, scale)
    };
    let canvas = if settings.convert_to_srgb {
        Canvas::srgb(width, height)?
    } else {
        Canvas::new(width, height, picture)?
    };
    canvas.draw_scaled(picture, 0, 0, width, height);
    Ok((canvas.into_picture()?, scale))
}

fn on_white(picture: &Picture) -> Result<Picture, PictureError> {
    let (width, height) = picture.size();
    let canvas = Canvas::new(width, height, picture)?;
    let whole = PixelRect {
        x: 0,
        y: 0,
        width,
        height,
    };
    canvas.fill(whole, 1.0);
    canvas.draw(picture, 0, 0);
    canvas.into_picture()
}

/// Never replaces a file: a second one with the same name gets a number, which
/// comes before the `ending`, such as `@2x.png`.
fn write_new(folder: &Path, name: &str, ending: &str, bytes: &[u8]) -> io::Result<PathBuf> {
    for number in 1.. {
        let path = if number == 1 {
            folder.join(format!("{name}{ending}"))
        } else {
            folder.join(format!("{name} {number}{ending}"))
        };
        let mut file = match OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(file) => file,
            Err(error) if error.kind() == ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(error),
        };
        if let Err(error) = file.write_all(bytes) {
            // Half an image is of no use. The write error matters more.
            let _ = fs::remove_file(&path);
            return Err(error);
        }
        return Ok(path);
    }
    unreachable!("the numbers do not end")
}

/// `Screenshot 2026-12-29 at 20.15.03`, in local time, from milliseconds since
/// 1970. A colon is not allowed in the names that Finder shows.
pub fn file_name(taken_at: i64) -> String {
    let date = NSDate::dateWithTimeIntervalSince1970(taken_at as f64 / 1000.0);
    let formatter = NSDateFormatter::new();
    // Without a fixed locale, the date follows the person's calendar.
    formatter.setLocale(Some(&NSLocale::localeWithLocaleIdentifier(ns_string!(
        "en_US_POSIX"
    ))));
    formatter.setDateFormat(Some(ns_string!("yyyy-MM-dd 'at' HH.mm.ss")));
    format!("Screenshot {}", formatter.stringFromDate(&date))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::canvas::testing::{picture_of, pixels_of};

    fn source_of(picture: Picture) -> Source {
        Source {
            png: picture.encode(Format::Png, 2.0).unwrap(),
            picture,
            scale: 2.0,
            reduced: false,
        }
    }

    #[test]
    fn captures_in_the_same_second_get_their_own_files() {
        let folder = tempfile::tempdir().unwrap();
        let names: Vec<_> = (0..3)
            .map(|index| write_new(folder.path(), "Flick", "@2x.png", &[index]).unwrap())
            .map(|path| path.file_name().unwrap().to_owned())
            .collect();
        assert_eq!(names, ["Flick@2x.png", "Flick 2@2x.png", "Flick 3@2x.png"]);
        assert_eq!(fs::read(folder.path().join("Flick@2x.png")).unwrap(), [0]);
    }

    #[test]
    fn only_a_file_with_retina_pixels_says_so_in_its_name() {
        let folder = tempfile::tempdir().unwrap();
        let retina = source_of(picture_of(4, 2, &[200; 32]));
        let plain = Source {
            scale: 1.0,
            ..source_of(picture_of(4, 2, &[200; 32]))
        };
        let reduced = Source {
            reduced: true,
            ..source_of(picture_of(4, 2, &[200; 32]))
        };
        let shrinking = Settings {
            scale_to_1x: true,
            ..Settings::default()
        };
        let cases = [
            (&retina, Settings::default(), "Retina@2x.png"),
            (&retina, shrinking, "Retina.png"),
            (&plain, Settings::default(), "Retina 2.png"),
            (&reduced, Settings::default(), "Retina 3.png"),
        ];
        for (source, settings, name) in cases {
            let path = source.save(&settings, folder.path(), "Retina").unwrap();
            assert_eq!(path.file_name().unwrap(), name);
        }
    }

    #[test]
    fn an_edit_replaces_the_saved_file_unless_someone_changed_it() {
        let folder = tempfile::tempdir().unwrap();
        let settings = Settings::default();
        let before = source_of(picture_of(1, 1, &[1, 1, 1, 255]));
        let after = source_of(picture_of(1, 1, &[9, 9, 9, 255]));
        let path = before.save(&settings, folder.path(), "Flick").unwrap();
        let file = saved_file(path.clone()).unwrap();

        let file = after.replace(&settings, &file).unwrap();
        assert_eq!(fs::read(&path).unwrap(), after.png);
        assert_eq!(fs::read_dir(folder.path()).unwrap().count(), 1);

        let old = SavedFile {
            modified: file.modified - 1,
            ..file
        };
        assert!(matches!(
            before.replace(&settings, &old),
            Err(OutputError::Changed(_))
        ));
        assert_eq!(fs::read(&path).unwrap(), after.png);
    }

    #[test]
    fn an_edit_with_other_pixels_per_point_also_changes_the_name() {
        let folder = tempfile::tempdir().unwrap();
        let settings = Settings::default();
        let retina = source_of(picture_of(4, 2, &[200; 32]));
        let reduced = Source {
            reduced: true,
            ..source_of(picture_of(2, 1, &[9; 8]))
        };
        let path = retina.save(&settings, folder.path(), "Flick").unwrap();
        let mut file = saved_file(path).unwrap();
        for (source, name) in [(&reduced, "Flick.png"), (&retina, "Flick@2x.png")] {
            file = source.replace(&settings, &file).unwrap();
            assert_eq!(file.path, folder.path().join(name));
            assert_eq!(fs::read(&file.path).unwrap(), source.png);
            assert_eq!(fs::read_dir(folder.path()).unwrap().count(), 1);
        }
    }

    #[test]
    fn a_folder_that_is_missing_is_named_in_the_error_and_not_created() {
        let folder = tempfile::tempdir().unwrap();
        let missing = folder.path().join("unplugged");
        let error = source_of(picture_of(1, 1, &[0, 0, 0, 255]))
            .save(&Settings::default(), &missing, "Flick")
            .unwrap_err();
        assert!(error.to_string().contains(&missing.display().to_string()));
        assert!(!missing.exists());
    }

    #[test]
    fn the_stored_file_is_used_unless_a_setting_changes_its_pixels() {
        // The bytes are no PNG, so encoding the picture again would show.
        let source = Source {
            png: vec![1, 2, 3],
            ..source_of(picture_of(4, 2, &[200; 32]))
        };
        let plain = Settings::default();
        assert_eq!(*source.for_clipboard(&plain).unwrap(), [1, 2, 3]);
        assert_eq!(*source.for_file(&plain).unwrap().0, [1, 2, 3]);
        let changes = [
            Settings {
                scale_to_1x: true,
                ..Settings::default()
            },
            Settings {
                convert_to_srgb: true,
                ..Settings::default()
            },
        ];
        for settings in changes {
            let png = source.for_clipboard(&settings).unwrap();
            assert!(Picture::decode(&png).is_ok());
        }
    }

    #[test]
    fn a_retina_capture_shrinks_to_1x() {
        let picture = picture_of(4, 2, &[200; 32]);
        let settings = Settings {
            scale_to_1x: true,
            ..Settings::default()
        };
        let (small, scale) = prepare(&picture, 2.0, &settings).unwrap();
        assert_eq!((small.size(), scale), ((2, 1), 1.0));
        let (same, scale) = prepare(&small, 1.0, &settings).unwrap();
        assert_eq!((same.size(), scale), ((2, 1), 1.0));
    }

    #[test]
    fn transparent_corners_are_white_in_a_jpeg() {
        let clear = picture_of(1, 1, &[0, 0, 0, 0]);
        assert_eq!(pixels_of(&on_white(&clear).unwrap()), [255; 4]);
    }
}
