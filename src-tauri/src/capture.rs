//! Takes one capture and hands it on.

use std::{
    io,
    time::{SystemTime, UNIX_EPOCH},
};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

use crate::{
    canvas::{Canvas, Shadow},
    clipboard,
    clipboard::ClipboardError,
    editor,
    geometry::Rect,
    history,
    library::{self, Entry, LibraryError, Mode},
    output::{self, OutputError, Source},
    picture::{Picture, PictureError},
    presets,
    screen::{self, Frozen, ScreenError},
    settings::{self, Settings},
    sound,
    store::Store,
    text::TextError,
    thumbnails,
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
    #[error(transparent)]
    Output(#[from] OutputError),
    #[error(transparent)]
    Text(#[from] TextError),
    #[error(transparent)]
    Library(#[from] LibraryError),
    #[error(transparent)]
    App(#[from] tauri::Error),
    #[error("The saved file could not be read: {0}")]
    SavedFile(#[from] io::Error),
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

/// What comes after a capture, besides what the settings say.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Next {
    Nothing,
    Annotate,
}

#[derive(Clone, Debug)]
pub struct Capture {
    pub picture: Picture,
    /// Pixels per point.
    pub scale: f64,
    pub mode: Mode,
}

/// The area that "Capture Last Area" takes again.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct LastArea {
    /// The hardware of the display, because its number changes between starts.
    pub display: String,
    pub area: Rect,
}

impl LastArea {
    pub fn target(&self) -> Target {
        Target::Area { area: self.area }
    }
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
    let (picture, mode) = match target {
        Target::Area { area } => {
            let pixels = area
                .to_pixels(scale, frozen.picture.size())
                .ok_or(CaptureError::EmptyArea)?;
            remember_area(app, frozen, area);
            (frozen.picture.crop(pixels)?, Mode::Area)
        }
        Target::Window { id, shadow } => {
            let window = screen::capture_window(id)?;
            // A background draws its own shadow.
            let on_background = settings::current(app).preset_for(Mode::Window).is_some();
            let picture = if shadow && !on_background {
                add_shadow(&window, scale)?
            } else {
                window
            };
            (picture, Mode::Window)
        }
        Target::Fullscreen => (frozen.picture.clone(), Mode::Fullscreen),
    };
    Ok(Capture {
        picture,
        scale,
        mode,
    })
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

/// Does what the settings say should happen after a capture. It is stored first,
/// so that a full clipboard or a missing folder never loses it.
pub fn deliver(
    app: &AppHandle,
    capture: &Capture,
    display: u32,
    next: Next,
) -> Result<(), CaptureError> {
    let settings = settings::current(app);
    // First, because storing a large capture takes a moment.
    if settings.play_sound {
        sound::play_capture();
    }
    let library = library::of(app)?;
    let entry = Entry {
        taken_at: now(),
        added_at: now(),
        kept: settings.keep_history,
    };
    let mut record = library.add(capture, entry)?;
    let mut source = Source::of(&library, &record)?;
    // The pixels in memory do not have to be decoded.
    source.picture = capture.picture.clone();
    if let Some(preset) = settings.preset_for(capture.mode) {
        if let Some(problem) = presets::apply(app, record.id, preset) {
            thumbnails::show_notice(app, problem);
        }
        record = library.find(record.id)?;
        source = Source::of(&library, &record)?;
    }
    let id = record.id;
    let name = output::file_name(record.taken_at);
    if next == Next::Annotate {
        // Without the editor, the capture still goes where the settings say.
        if let Err(error) = editor::open(app, &record) {
            thumbnails::show_notice(app, format!("The editor could not open: {error}"));
        }
    }
    if settings.show_thumbnail {
        thumbnails::show_capture(app, record, display);
    }
    history::changed(app);
    if settings.copy_after_capture {
        // The capture must still be saved.
        if let Err(error) = copy(app, id, &source, &settings) {
            thumbnails::show_notice(app, error.to_string());
        }
    }
    let saved = if settings.save_after_capture {
        save(app, id, &source, &settings, &name)
    } else {
        Ok(())
    };
    history::release(app, id);
    // Last, because a long history can take a while.
    history::delete_old(app);
    saved
}

fn copy(
    app: &AppHandle,
    id: i64,
    source: &Source,
    settings: &Settings,
) -> Result<(), CaptureError> {
    Ok(clipboard::copy_capture(
        app,
        id,
        &source.for_clipboard(settings)?,
    )?)
}

fn save(
    app: &AppHandle,
    id: i64,
    source: &Source,
    settings: &Settings,
    name: &str,
) -> Result<(), CaptureError> {
    let path = source.save(settings, &settings::save_folder(app), name)?;
    library::of(app)?.remember_saved_file(id, &output::saved_file(path)?)?;
    Ok(())
}

/// Milliseconds since 1970.
pub fn now() -> i64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH);
    since.map_or(0, |time| time.as_millis() as i64)
}
