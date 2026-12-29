//! The captures that wait in a corner of the screen.

use std::{
    fs,
    path::{Component, PathBuf},
    sync::{Mutex, MutexGuard, PoisonError},
};

use drag::{DragItem, DragResult, Image};
use objc2::MainThreadMarker;
use objc2_app_kit::{NSEvent, NSScreen};
use objc2_foundation::{NSPoint, NSRect, NSSize};
use serde::Serialize;
use tauri::{async_runtime::channel, ipc::Response, AppHandle, Emitter, Manager, WebviewWindow};
use tauri_nspanel::{ManagerExt, PanelLevel};

use crate::{
    capture, clipboard, history,
    library::{self, Record},
    output, panels,
    picture::{Format, Picture},
    screen,
    settings::{self, Corner},
    text::Found,
};

pub const LABEL: &str = "thumbnails";
const CHANGED_EVENT: &str = "thumbnails-changed";
/// Between the thumbnails and the edges of the screen, in points.
const MARGIN: f64 = 12.0;
/// The picture that follows the pointer during a drag, in pixels.
const DRAG_IMAGE: usize = 320;

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Card {
    Capture {
        key: u64,
        record: Record,
    },
    Notice {
        key: u64,
        text: String,
    },
    Text {
        key: u64,
        found: Found,
        copied: String,
    },
}

impl Card {
    fn key(&self) -> u64 {
        match self {
            Card::Capture { key, .. } | Card::Notice { key, .. } | Card::Text { key, .. } => *key,
        }
    }

    fn id(&self) -> Option<i64> {
        match self {
            Card::Capture { record, .. } => Some(record.id),
            Card::Notice { .. } | Card::Text { .. } => None,
        }
    }
}

#[derive(Default)]
struct Stack {
    /// From oldest to newest.
    cards: Vec<Card>,
    last_key: u64,
    /// The display of the newest card.
    display: u32,
    last_closed: Option<i64>,
}

#[derive(Default)]
pub struct Thumbnails(Mutex<Stack>);

impl Thumbnails {
    fn lock(&self) -> MutexGuard<'_, Stack> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

pub fn prepare(app: &AppHandle) -> tauri::Result<()> {
    panels::get_or_create_quiet(app, LABEL, PanelLevel::Status)?;
    Ok(())
}

pub fn show_capture(app: &AppHandle, record: Record, display: u32) {
    add(app, Some(display), |key| Card::Capture { key, record });
}

/// Tells a person something that has no capture to go with it, such as an error.
pub fn show_notice(app: &AppHandle, text: impl Into<String>) {
    let text = text.into();
    add(app, screen::display_with_pointer(), |key| Card::Notice {
        key,
        text,
    });
}

/// Shows text that is on the clipboard now.
pub fn show_text(app: &AppHandle, found: Found, copied: String) {
    add(app, screen::display_with_pointer(), |key| Card::Text {
        key,
        found,
        copied,
    });
}

fn add(app: &AppHandle, display: Option<u32>, card: impl FnOnce(u64) -> Card) {
    let thumbnails = app.state::<Thumbnails>();
    let mut stack = thumbnails.lock();
    stack.last_key += 1;
    let card = card(stack.last_key);
    stack.cards.push(card);
    if let Some(display) = display {
        stack.display = display;
    }
    send(app, &stack);
}

/// The page draws the cards, then says how much room they need.
fn send(app: &AppHandle, stack: &Stack) {
    if let Err(error) = app.emit_to(LABEL, CHANGED_EVENT, &stack.cards) {
        eprintln!("could not show the thumbnails: {error}");
    }
}

/// Shows an edited capture as it is now.
pub fn update(app: &AppHandle, changed: &Record) {
    let thumbnails = app.state::<Thumbnails>();
    let mut stack = thumbnails.lock();
    for card in &mut stack.cards {
        if let Card::Capture { record, .. } = card {
            if record.id == changed.id {
                record.clone_from(changed);
            }
        }
    }
    send(app, &stack);
}

pub fn shows(app: &AppHandle, id: i64) -> bool {
    let thumbnails = app.state::<Thumbnails>();
    let stack = thumbnails.lock();
    stack.cards.iter().any(|card| card.id() == Some(id))
}

/// Brings back the thumbnail that was closed last. After a restart that is the
/// newest capture.
pub fn restore_last(app: &AppHandle) {
    let last = app.state::<Thumbnails>().lock().last_closed.take();
    let found = library::with(app, |library| match last {
        Some(id) => library.find(id).map(Some),
        None => Ok(library.list()?.into_iter().next()),
    });
    match found {
        Ok(Some(record)) if !shows(app, record.id) => {
            let display = screen::display_with_pointer();
            add(app, display, |key| Card::Capture { key, record });
        }
        Ok(_) => {}
        Err(error) => show_notice(app, error),
    }
}

fn close(app: &AppHandle, key: u64) {
    let thumbnails = app.state::<Thumbnails>();
    let mut stack = thumbnails.lock();
    let Some(index) = stack.cards.iter().position(|card| card.key() == key) else {
        return;
    };
    let id = stack.cards.remove(index).id();
    if id.is_some() {
        stack.last_closed = id;
    }
    send(app, &stack);
    drop(stack);
    if let Some(id) = id {
        history::release(app, id);
    }
}

/// Removes the thumbnails of a deleted capture.
pub fn forget(app: &AppHandle, id: i64) {
    let thumbnails = app.state::<Thumbnails>();
    let mut stack = thumbnails.lock();
    stack.cards.retain(|card| card.id() != Some(id));
    stack.last_closed = stack.last_closed.filter(|last| *last != id);
    send(app, &stack);
}

/// The corner of the display, without the Dock and the menu bar.
fn frame(visible: NSRect, size: NSSize, corner: Corner) -> NSRect {
    let width = size.width.min(visible.size.width - 2.0 * MARGIN);
    let height = size.height.min(visible.size.height - 2.0 * MARGIN);
    let left = visible.origin.x + MARGIN;
    let right = visible.origin.x + visible.size.width - width - MARGIN;
    let bottom = visible.origin.y + MARGIN;
    let top = visible.origin.y + visible.size.height - height - MARGIN;
    let (x, y) = match corner {
        Corner::BottomLeft => (left, bottom),
        Corner::BottomRight => (right, bottom),
        Corner::TopLeft => (left, top),
        Corner::TopRight => (right, top),
    };
    NSRect::new(NSPoint::new(x, y), NSSize::new(width, height))
}

#[tauri::command]
pub fn thumbnails(thumbnails: tauri::State<Thumbnails>) -> Vec<Card> {
    thumbnails.lock().cards.clone()
}

#[tauri::command]
pub fn close_thumbnail(app: AppHandle, key: u64) {
    close(&app, key);
}

/// Fits the panel to its cards, so that it covers nothing else. It stays hidden
/// without cards. Runs on the main thread, as commands that are not async do.
#[tauri::command]
pub fn fit_thumbnails(app: AppHandle, width: f64, height: f64) -> Result<(), String> {
    let mtm = MainThreadMarker::new().ok_or("not on the main thread")?;
    let panel = app
        .get_webview_panel(LABEL)
        .map_err(|_| "there is no panel for thumbnails")?;
    let thumbnails = app.state::<Thumbnails>();
    let stack = thumbnails.lock();
    if stack.cards.is_empty() || height <= 0.0 {
        panel.hide();
        return Ok(());
    }
    let screens = NSScreen::screens(mtm);
    let screen = screens
        .iter()
        .find(|screen| screen::id_of(screen) == Some(stack.display))
        .or_else(|| NSScreen::mainScreen(mtm))
        .ok_or("no display is connected")?;
    let corner = settings::current(&app).thumbnail_corner;
    let frame = frame(screen.visibleFrame(), NSSize::new(width, height), corner);
    panel.as_panel().setFrame_display(frame, true);
    panel.show();
    Ok(())
}

/// A small PNG of the capture.
#[tauri::command(async)]
pub fn capture_preview(app: AppHandle, id: i64) -> Result<Response, String> {
    let png = library::with(&app, |library| library.preview_png(id))?;
    Ok(Response::new(png))
}

#[tauri::command(async)]
pub fn copy_capture(app: AppHandle, id: i64) -> Result<(), String> {
    let record = find(&app, id)?;
    let settings = settings::current(&app);
    let png = output::for_clipboard(&picture(&app, id)?, record.scale, &settings)
        .map_err(|e| e.to_string())?;
    clipboard::copy_png(&png).map_err(|e| e.to_string())
}

/// Saves to the folder from the settings and returns the new file.
#[tauri::command(async)]
pub fn save_capture(app: AppHandle, id: i64) -> Result<PathBuf, String> {
    let folder = settings::current(&app).folder;
    save_to(&app, id, folder)
}

/// Whether the pointer is on the thumbnails. The page cannot know, because
/// WebKit reports no movement to a window without the keys.
#[tauri::command]
pub fn pointer_on_thumbnails(app: AppHandle) -> bool {
    let Ok(panel) = app.get_webview_panel(LABEL) else {
        return false;
    };
    let frame = panel.as_panel().frame();
    let pointer = NSEvent::mouseLocation();
    panel.is_visible()
        && (frame.origin.x..frame.origin.x + frame.size.width).contains(&pointer.x)
        && (frame.origin.y..frame.origin.y + frame.size.height).contains(&pointer.y)
}

/// Writes the file that a drag will carry. Each drag gets its own folder,
/// because an app can still be reading the file of the last one.
#[tauri::command(async)]
pub fn prepare_drag(app: AppHandle, id: i64) -> Result<PathBuf, String> {
    let folder = drag_folder(&app)
        .map_err(|e| e.to_string())?
        .join(capture::now().to_string());
    save_to(&app, id, folder)
}

/// Hands `file` to the system's drag and drop. Returns once the drag is over,
/// and says whether another app took the file.
#[tauri::command]
pub async fn drag_capture(window: WebviewWindow, id: i64, file: PathBuf) -> Result<bool, String> {
    let app = window.app_handle().clone();
    let folder = drag_folder(&app).map_err(|e| e.to_string())?;
    if !file.starts_with(&folder) || file.components().any(|part| part == Component::ParentDir) {
        return Err("This file does not belong to a capture.".to_owned());
    }
    let image = picture(&app, id)?
        .fit(DRAG_IMAGE)
        .and_then(|small| small.encode(Format::Png, 2.0))
        .map_err(|e| e.to_string())?;
    let (sender, mut ended) = channel(1);
    let start = move || {
        let result = drag::start_drag(
            &window,
            DragItem::Files(vec![file]),
            Image::Raw(image),
            move |result, _| {
                // The page is gone if nobody listens, so nobody needs the answer.
                let _ = sender.try_send(matches!(result, DragResult::Dropped));
            },
            drag::Options::default(),
        );
        if let Err(error) = result {
            eprintln!("could not start the drag: {error}");
        }
    };
    app.run_on_main_thread(start).map_err(|e| e.to_string())?;
    ended
        .recv()
        .await
        .ok_or_else(|| "The drag could not start.".to_owned())
}

/// Files for drags stay until the next start, because the other app can read
/// them long after the drop.
pub fn clear_drags(app: &AppHandle) {
    let cleared = drag_folder(app).map(fs::remove_dir_all);
    match cleared {
        Ok(Err(error)) if error.kind() != std::io::ErrorKind::NotFound => {
            eprintln!("could not remove old drag files: {error}");
        }
        Err(error) => eprintln!("could not remove old drag files: {error}"),
        Ok(_) => {}
    }
}

fn drag_folder(app: &AppHandle) -> tauri::Result<PathBuf> {
    Ok(app.path().app_cache_dir()?.join("drag"))
}

fn save_to(app: &AppHandle, id: i64, folder: PathBuf) -> Result<PathBuf, String> {
    let record = find(app, id)?;
    let settings = settings::current(app);
    let name = output::file_name(record.taken_at);
    output::save(&picture(app, id)?, record.scale, &settings, &folder, &name)
        .map_err(|e| e.to_string())
}

pub fn find(app: &AppHandle, id: i64) -> Result<Record, String> {
    library::with(app, |library| library.find(id))
}

pub fn picture(app: &AppHandle, id: i64) -> Result<Picture, String> {
    library::with(app, |library| library.picture(id))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tall_stack_stays_between_the_dock_and_the_menu_bar() {
        let visible = NSRect::new(NSPoint::new(-1920.0, 80.0), NSSize::new(1920.0, 970.0));
        let tall = NSSize::new(200.0, 5000.0);
        for corner in [
            Corner::BottomLeft,
            Corner::BottomRight,
            Corner::TopLeft,
            Corner::TopRight,
        ] {
            let frame = frame(visible, tall, corner);
            assert_eq!((frame.origin.y, frame.size.height), (92.0, 946.0));
        }
        let small = NSSize::new(200.0, 100.0);
        assert_eq!(
            frame(visible, small, Corner::TopRight).origin,
            NSPoint::new(-212.0, 938.0)
        );
    }
}
