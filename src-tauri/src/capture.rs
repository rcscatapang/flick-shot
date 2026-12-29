//! Takes one capture and hands it on.

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

use crate::{
    canvas::{Canvas, Shadow},
    clipboard,
    clipboard::ClipboardError,
    geometry::Rect,
    picture::{Format, Picture, PictureError},
    screen::{self, Frozen, ScreenError},
    store::Store,
};

const LAST_AREA: &str = "last_area";

/// The shadow of a window, in points. macOS shrinks the window when it adds its
/// own, which would change the pixels.
const SHADOW_MARGIN: f64 = 56.0;
const SHADOW_DROP: f64 = 16.0;
const SHADOW_BLUR: f64 = 40.0;
const SHADOW_OPACITY: f64 = 0.45;

#[derive(Debug, thiserror::Error)]
pub enum CaptureError {
    #[error(transparent)]
    Screen(#[from] ScreenError),
    #[error(transparent)]
    Picture(#[from] PictureError),
    #[error(transparent)]
    Clipboard(#[from] ClipboardError),
    #[error("The area is empty.")]
    EmptyArea,
    #[error("The display is not connected.")]
    NoDisplay,
}

/// What to capture on one display.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Target {
    /// In points, from the display's top left.
    Area {
        area: Rect,
    },
    Window {
        id: u32,
        shadow: bool,
    },
    Fullscreen,
}

#[derive(Clone, Debug)]
pub struct Capture {
    pub picture: Picture,
    /// Pixels per point.
    pub scale: f64,
}

/// The area that "Capture Last Area" takes again.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct LastArea {
    /// The hardware of the display, because its number changes between starts.
    pub display: String,
    pub area: Rect,
}

pub fn last_area(app: &AppHandle) -> Option<LastArea> {
    app.state::<Store>()
        .recall(LAST_AREA)
        .unwrap_or_else(|error| {
            eprintln!("could not read the last area: {error}");
            None
        })
}

pub fn take(app: &AppHandle, frozen: &Frozen, target: Target) -> Result<Capture, CaptureError> {
    let scale = frozen.display.scale;
    let picture = match target {
        Target::Area { area } => {
            let pixels = area
                .to_pixels(scale, frozen.picture.size())
                .ok_or(CaptureError::EmptyArea)?;
            remember_area(app, frozen, area);
            frozen.picture.crop(pixels)?
        }
        Target::Window { id, shadow } => {
            let window = screen::capture_window(id)?;
            if shadow {
                add_shadow(&window, scale)?
            } else {
                window
            }
        }
        Target::Fullscreen => frozen.picture.clone(),
    };
    Ok(Capture { picture, scale })
}

fn remember_area(app: &AppHandle, frozen: &Frozen, area: Rect) {
    let last = LastArea {
        display: screen::hardware(frozen.display.id),
        area,
    };
    if let Err(error) = app.state::<Store>().remember(LAST_AREA, &last) {
        eprintln!("could not remember the area: {error}");
    }
}

fn add_shadow(window: &Picture, scale: f64) -> Result<Picture, PictureError> {
    let margin = (SHADOW_MARGIN * scale).round() as usize;
    let (width, height) = window.size();
    let canvas = Canvas::new(width + 2 * margin, height + 2 * margin, window)?;
    canvas.set_shadow(Shadow {
        drop: SHADOW_DROP * scale,
        blur: SHADOW_BLUR * scale,
        opacity: SHADOW_OPACITY,
    });
    canvas.draw(window, margin, margin);
    canvas.into_picture()
}

pub fn deliver(capture: &Capture) -> Result<(), CaptureError> {
    let png = capture.picture.encode(Format::Png, capture.scale)?;
    clipboard::copy_png(&png)?;
    Ok(())
}
