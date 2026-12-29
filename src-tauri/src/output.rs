//! Turns a picture into the bytes and files that leave Flick.

use std::{
    borrow::Cow,
    fs::{self, OpenOptions},
    io::{self, ErrorKind, Write},
    path::{Path, PathBuf},
};

use objc2_foundation::{ns_string, NSDate, NSDateFormatter, NSLocale};
use tauri::AppHandle;

use crate::{
    canvas::Canvas,
    clipboard,
    geometry::PixelRect,
    library::{self, Library, LibraryError, Record},
    picture::{Format, Picture, PictureError},
    settings::{self, FileFormat, Settings},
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
}

/// A stored capture on its way out of Flick.
pub struct Source {
    /// The file in the library. It is already the PNG that most people want.
    pub png: Vec<u8>,
    pub picture: Picture,
    /// Pixels per point.
    pub scale: f64,
}

impl Source {
    pub fn of(library: &Library, record: &Record) -> Result<Source, LibraryError> {
        let png = library.picture_png(record.id)?;
        Ok(Source {
            picture: Picture::decode(&png)?,
            png,
            scale: record.scale,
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
        write_new(folder, name, extension, &bytes).map_err(|reason| OutputError::Folder {
            folder: folder.to_owned(),
            reason,
        })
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
    clipboard::copy_png(&png).map_err(|e| e.to_string())
}

/// Saves to the folder from the settings and returns the new file.
#[tauri::command(async)]
pub fn save_capture(app: AppHandle, id: i64) -> Result<PathBuf, String> {
    let folder = settings::save_folder(&app);
    save_to(&app, id, &folder)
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

/// Never replaces a file: a second one with the same name gets a number.
fn write_new(folder: &Path, name: &str, extension: &str, bytes: &[u8]) -> io::Result<PathBuf> {
    for number in 1.. {
        let path = if number == 1 {
            folder.join(format!("{name}.{extension}"))
        } else {
            folder.join(format!("{name} {number}.{extension}"))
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

/// `Flick 2026-12-29 at 20.15.03`, in local time, from milliseconds since 1970. A colon is not allowed in the
/// names that Finder shows.
pub fn file_name(taken_at: i64) -> String {
    let date = NSDate::dateWithTimeIntervalSince1970(taken_at as f64 / 1000.0);
    let formatter = NSDateFormatter::new();
    // Without a fixed locale, the date follows the person's calendar.
    formatter.setLocale(Some(&NSLocale::localeWithLocaleIdentifier(ns_string!(
        "en_US_POSIX"
    ))));
    formatter.setDateFormat(Some(ns_string!("yyyy-MM-dd 'at' HH.mm.ss")));
    format!("Flick {}", formatter.stringFromDate(&date))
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
        }
    }

    #[test]
    fn captures_in_the_same_second_get_their_own_files() {
        let folder = tempfile::tempdir().unwrap();
        let names: Vec<_> = (0..3)
            .map(|index| write_new(folder.path(), "Flick", "png", &[index]).unwrap())
            .map(|path| path.file_name().unwrap().to_owned())
            .collect();
        assert_eq!(names, ["Flick.png", "Flick 2.png", "Flick 3.png"]);
        assert_eq!(fs::read(folder.path().join("Flick.png")).unwrap(), [0]);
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
