//! Turns a picture into the bytes and files that leave Flick.

use std::{
    fs::{self, OpenOptions},
    io::{self, ErrorKind, Write},
    path::{Path, PathBuf},
};

use objc2_foundation::{ns_string, NSDate, NSDateFormatter, NSLocale};

use crate::{
    canvas::Canvas,
    geometry::PixelRect,
    picture::{Format, Picture, PictureError},
    settings::{FileFormat, Settings},
};

#[derive(Debug, thiserror::Error)]
pub enum OutputError {
    #[error(transparent)]
    Picture(#[from] PictureError),
    #[error("Flick could not save to {}: {reason}", folder.display())]
    Folder { folder: PathBuf, reason: io::Error },
}

/// Applies the choices for size and color. Returns the picture and its pixels
/// per point.
fn prepare(
    picture: &Picture,
    scale: f64,
    settings: &Settings,
) -> Result<(Picture, f64), PictureError> {
    let shrink = settings.scale_to_1x && scale > 1.0;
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

/// The clipboard always gets PNG, which every app reads and which keeps
/// transparent corners.
pub fn for_clipboard(
    picture: &Picture,
    scale: f64,
    settings: &Settings,
) -> Result<Vec<u8>, PictureError> {
    let (picture, scale) = prepare(picture, scale, settings)?;
    picture.encode(Format::Png, scale)
}

fn for_file(
    picture: &Picture,
    scale: f64,
    settings: &Settings,
) -> Result<(Vec<u8>, &'static str), PictureError> {
    let (picture, scale) = prepare(picture, scale, settings)?;
    match settings.format {
        FileFormat::Png => Ok((picture.encode(Format::Png, scale)?, "png")),
        FileFormat::Jpeg => {
            let quality = f64::from(settings.quality) / 100.0;
            // JPEG has no transparency, and transparent corners would turn black.
            let picture = on_white(&picture)?;
            Ok((picture.encode(Format::Jpeg { quality }, scale)?, "jpg"))
        }
    }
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

/// Writes the picture to `folder` and returns the new file.
pub fn save(
    picture: &Picture,
    scale: f64,
    settings: &Settings,
    folder: &Path,
    name: &str,
) -> Result<PathBuf, OutputError> {
    let (bytes, extension) = for_file(picture, scale, settings)?;
    write_new(folder, name, extension, &bytes).map_err(|reason| OutputError::Folder {
        folder: folder.to_owned(),
        reason,
    })
}

/// Never replaces a file: a second one with the same name gets a number.
fn write_new(folder: &Path, name: &str, extension: &str, bytes: &[u8]) -> io::Result<PathBuf> {
    fs::create_dir_all(folder)?;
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

    #[test]
    fn captures_in_the_same_second_get_their_own_files() {
        let folder = tempfile::tempdir().unwrap();
        let new = folder.path().join("new");
        let names: Vec<_> = (0..3)
            .map(|index| write_new(&new, "Flick", "png", &[index]).unwrap())
            .map(|path| path.file_name().unwrap().to_owned())
            .collect();
        assert_eq!(names, ["Flick.png", "Flick 2.png", "Flick 3.png"]);
        assert_eq!(fs::read(new.join("Flick.png")).unwrap(), [0]);
    }

    #[test]
    fn a_folder_that_cannot_be_written_is_named_in_the_error() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("file");
        fs::write(&file, "").unwrap();
        let picture = picture_of(1, 1, &[0, 0, 0, 255]);
        let error = save(&picture, 1.0, &Settings::default(), &file, "Flick").unwrap_err();
        assert!(error.to_string().contains(&file.display().to_string()));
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
