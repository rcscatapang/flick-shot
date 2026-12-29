//! The windows that edit a capture.

use std::{fs, path::PathBuf};

use objc2::MainThreadMarker;
use objc2_app_kit::{NSColor, NSColorSampler, NSColorSpace, NSScreen, NSWorkspace};
use serde::{Deserialize, Serialize};
use tauri::{
    async_runtime::channel,
    ipc::{InvokeBody, Request, Response},
    AppHandle, Manager, WebviewUrl, WebviewWindowBuilder,
};

use crate::{
    canvas::Canvas,
    export::{self, Edit},
    history,
    library::{self, Library, Record},
    picture::{Format, Picture, PictureError},
    pins, thumbnails, windows,
};

pub const LABEL: &str = "editor-";

/// The window that edits the capture with this id.
pub fn label(id: i64) -> String {
    format!("{LABEL}{id}")
}

/// In pixels.
const LARGEST_BACKGROUND: usize = 3840;
/// Room for the toolbars around the picture, in points.
const CHROME: (f64, f64) = (48.0, 150.0);
const SMALLEST: (f64, f64) = (860.0, 520.0);
/// A new window covers at most this part of the screen.
const LARGEST: f64 = 0.85;

#[derive(Serialize)]
pub struct Opened {
    record: Record,
    /// The saved document of an earlier edit, as JSON.
    document: Option<String>,
}

/// Comes before the pictures in the body of `save_edit`.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Header {
    id: i64,
    document: String,
    /// The document covers something, also outside of the crop.
    has_redactions: bool,
    /// 0 if there are no annotations.
    overlay_length: usize,
    /// `None` without a frame.
    backdrop: Option<Size>,
    edit: Edit,
}

#[derive(Clone, Copy, Deserialize)]
struct Size {
    width: usize,
    height: usize,
}

/// Opens the editor for a capture, or shows the one that is open.
#[tauri::command]
pub async fn open_editor(app: AppHandle, id: i64) -> Result<(), String> {
    let record = library::find(&app, id)?;
    open(&app, &record).map_err(|e| e.to_string())
}

fn open(app: &AppHandle, record: &Record) -> tauri::Result<()> {
    let label = label(record.id);
    windows::show_dock_icon(app);
    if let Some(window) = app.get_webview_window(&label) {
        window.unminimize()?;
        return window.set_focus();
    }
    let monitor = app
        .cursor_position()
        .and_then(|at| app.monitor_from_point(at.x, at.y))?
        .or(app.primary_monitor()?);
    let screen = monitor.map_or((1440.0, 900.0), |monitor| {
        let size = monitor.size().to_logical::<f64>(monitor.scale_factor());
        (size.width, size.height)
    });
    let fit = |pixels: u32, chrome: f64, smallest: f64, screen: f64| {
        (f64::from(pixels) / record.scale + chrome)
            .min(screen * LARGEST)
            .max(smallest)
    };
    WebviewWindowBuilder::new(app, label, WebviewUrl::App("index.html".into()))
        .title("Flick")
        .inner_size(
            fit(record.width, CHROME.0, SMALLEST.0, screen.0),
            fit(record.height, CHROME.1, SMALLEST.1, screen.1),
        )
        .min_inner_size(SMALLEST.0, SMALLEST.1)
        .center()
        // The page takes dropped images itself.
        .disable_drag_drop_handler()
        .build()?
        .set_focus()
}

#[tauri::command(async)]
pub fn load_edit(app: AppHandle, id: i64) -> Result<Opened, String> {
    library::with(&app, |library| {
        Ok(Opened {
            record: library.find(id)?,
            document: library.document(id)?,
        })
    })
}

/// The bytes of the PNG that the editor starts from.
#[tauri::command(async)]
pub fn original_picture(app: AppHandle, id: i64) -> Result<Response, String> {
    library::with(&app, |library| library.original_png(id)).map(Response::new)
}

/// The body is the length of the header in four bytes, the header as JSON, the
/// overlay as PNG, and the pixels of the backdrop if the edit has a frame. The
/// page cannot do anything else while it makes a PNG, and a backdrop is large.
#[tauri::command(async)]
pub fn save_edit(app: AppHandle, request: Request) -> Result<Record, String> {
    let InvokeBody::Raw(body) = request.body() else {
        return Err("The edit has no picture.".to_owned());
    };
    let (header, pictures) = split(body).ok_or("The edit is not complete.")?;
    let header: Header = serde_json::from_slice(header).map_err(|e| e.to_string())?;
    let (overlay, backdrop) = pictures
        .split_at_checked(header.overlay_length)
        .ok_or("The edit is not complete.")?;
    let record = library::with(&app, |library| store(library, &header, overlay, backdrop))?;
    thumbnails::update(&app, &record);
    pins::update(&app, &record);
    history::changed(&app);
    Ok(record)
}

fn split(body: &[u8]) -> Option<(&[u8], &[u8])> {
    let (length, rest) = body.split_first_chunk::<4>()?;
    rest.split_at_checked(u32::from_le_bytes(*length) as usize)
}

fn store(
    library: &Library,
    header: &Header,
    overlay: &[u8],
    backdrop: &[u8],
) -> Result<Record, library::LibraryError> {
    let original = Picture::decode(&library.original_png(header.id)?)?;
    let overlay = match overlay {
        [] => None,
        png => Some(Picture::decode(png)?),
    };
    let backdrop = match header.backdrop {
        Some(size) => Some(picture_of(size, backdrop)?),
        None => None,
    };
    let picture = export::render(&original, &header.edit, overlay.as_ref(), backdrop.as_ref())?;
    library.save_edit(header.id, &header.document, &picture, header.has_redactions)
}

/// `pixels` are the red, green, blue, and alpha values that a page reads from a
/// canvas. They have to be opaque, because CoreGraphics expects colors that are
/// multiplied by their alpha.
fn picture_of(size: Size, pixels: &[u8]) -> Result<Picture, PictureError> {
    let Size { width, height } = size;
    let length = width.checked_mul(height).and_then(|n| n.checked_mul(4));
    if pixels.is_empty() || length != Some(pixels.len()) {
        return Err(PictureError::Draw);
    }
    let mut canvas = Canvas::srgb(width, height)?;
    canvas.set_pixels(pixels);
    canvas.into_picture()
}

/// The picture behind the windows, or the file at `path`, as a JPEG that is not
/// larger than a background needs.
#[tauri::command]
pub async fn background_image(app: AppHandle, path: Option<PathBuf>) -> Result<Response, String> {
    let path = match path {
        Some(path) => path,
        None => desktop_picture(&app).await?,
    };
    let shown = path.display().to_string();
    let jpeg = fs::read(&path)
        .map_err(|e| format!("The background {shown} could not be read: {e}"))
        .and_then(|bytes| shrink(&bytes).map_err(|e| format!("{shown}: {e}")))?;
    Ok(Response::new(jpeg))
}

fn shrink(image: &[u8]) -> Result<Vec<u8>, PictureError> {
    let format = Format::Jpeg { quality: 0.9 };
    Picture::decode_small(image, LARGEST_BACKGROUND)?.encode(format, 1.0)
}

/// AppKit answers only on the main thread.
async fn desktop_picture(app: &AppHandle) -> Result<PathBuf, String> {
    let (sender, mut found) = channel(1);
    app.run_on_main_thread(move || {
        let url = MainThreadMarker::new()
            .and_then(NSScreen::mainScreen)
            .and_then(|screen| NSWorkspace::sharedWorkspace().desktopImageURLForScreen(&screen));
        let path = url.and_then(|url| url.to_file_path());
        // The command is gone if nobody listens.
        let _ = sender.try_send(path);
    })
    .map_err(|e| e.to_string())?;
    let path = found.recv().await.flatten();
    path.ok_or_else(|| "macOS does not say which desktop picture is used.".to_owned())
}

/// Shows the magnifier of macOS, and returns the color of the chosen point as
/// `#rrggbb`. Returns nothing if a person cancels.
#[tauri::command]
pub async fn pick_color(app: AppHandle) -> Result<Option<String>, String> {
    let (sender, mut picked) = channel(1);
    app.run_on_main_thread(move || {
        let handler = block2::RcBlock::new(move |color: *mut NSColor| {
            // SAFETY: AppKit passes a color or null, and it lives during the call.
            let color = unsafe { color.as_ref() }.and_then(hex);
            // The window is gone if nobody listens.
            let _ = sender.try_send(color);
        });
        // SAFETY: the block takes the one argument that AppKit passes.
        unsafe { NSColorSampler::new().showSamplerWithSelectionHandler(&handler) };
    })
    .map_err(|e| e.to_string())?;
    Ok(picked.recv().await.flatten())
}

fn hex(color: &NSColor) -> Option<String> {
    let color = color.colorUsingColorSpace(&NSColorSpace::sRGBColorSpace())?;
    let part = |value: f64| (value.clamp(0.0, 1.0) * 255.0).round() as u8;
    Some(format!(
        "#{:02x}{:02x}{:02x}",
        part(color.redComponent()),
        part(color.greenComponent()),
        part(color.blueComponent())
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::canvas::testing::pixels_of;

    #[test]
    fn a_body_that_ends_early_is_refused() {
        assert_eq!(
            split(&[2, 0, 0, 0, b'{', b'}', 9]),
            Some((&b"{}"[..], &[9][..]))
        );
        assert_eq!(split(&[3, 0, 0, 0, b'{', b'}']), None);
        assert_eq!(split(&[3, 0]), None);
    }

    #[test]
    fn a_backdrop_needs_exactly_its_pixels() {
        let size = |width, height| Size { width, height };
        let pixels = [10, 20, 30, 255, 40, 50, 60, 255];
        let picture = picture_of(size(2, 1), &pixels).unwrap();
        assert_eq!(pixels_of(&picture), pixels);
        for wrong in [size(1, 1), size(2, 2), size(0, 0), size(usize::MAX, 2)] {
            assert!(picture_of(wrong, &pixels).is_err());
        }
    }

    #[test]
    fn a_picked_color_is_written_in_srgb() {
        let color = NSColor::colorWithSRGBRed_green_blue_alpha(1.0, 0.5, 0.0, 1.0);
        assert_eq!(hex(&color).as_deref(), Some("#ff8000"));
    }
}
