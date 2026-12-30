//! The captures that wait in a corner of the screen.

use std::{
    fs, io,
    path::PathBuf,
    ptr::NonNull,
    sync::{Mutex, MutexGuard, PoisonError},
};

use block2::RcBlock;
use drag::{DragItem, DragResult, Image};
use objc2::MainThreadMarker;
use objc2_app_kit::{NSApplication, NSEvent, NSEventMask};
use objc2_foundation::{NSPoint, NSRect, NSSize};
use serde::Serialize;
use tauri::{async_runtime::channel, ipc::Response, AppHandle, Emitter, Manager, WebviewWindow};
use tauri_nspanel::{ManagerExt, PanelLevel};
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons, MessageDialogKind};

use crate::{
    capture,
    geometry::{Point, Rect},
    history,
    library::{self, Record},
    output, panels,
    picture::{Format, Picture},
    screen,
    settings::{self, Corner},
    text::Found,
    tray,
};

pub const LABEL: &str = "thumbnails";
const CHANGED_EVENT: &str = "thumbnails-changed";
const POINTER_EVENT: &str = "thumbnails-pointer";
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
        /// Nothing is lost if a person misses it, so it closes by itself.
        passing: bool,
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
pub struct Thumbnails {
    stack: Mutex<Stack>,
    /// Where the page last heard that the pointer is.
    pointer: Mutex<Option<Point>>,
}

impl Thumbnails {
    fn lock(&self) -> MutexGuard<'_, Stack> {
        self.stack.lock().unwrap_or_else(PoisonError::into_inner)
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
/// It stays until they close it.
pub fn show_notice(app: &AppHandle, text: impl Into<String>) {
    add_notice(app, text.into(), false);
}

pub fn show_passing_notice(app: &AppHandle, text: impl Into<String>) {
    add_notice(app, text.into(), true);
}

fn add_notice(app: &AppHandle, text: String, passing: bool) {
    add(app, screen::display_with_pointer(), |key| Card::Notice {
        key,
        text,
        passing,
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
    tray::refresh(app);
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

/// Asks first if that deletes captures. "Restore Last Thumbnail" brings back the
/// newest one. Runs on the main thread, as every menu event does.
pub fn close_all(app: &AppHandle) {
    let cards = app.state::<Thumbnails>().lock().cards.clone();
    let mut lost = 0;
    for card in &cards {
        if let Card::Capture { record, .. } = card {
            lost += usize::from(history::needs_thumbnail(app, record));
        }
    }
    // A capture that arrives during the question stays.
    let keys: Vec<u64> = cards.iter().map(Card::key).collect();
    if lost == 0 {
        return close_these(app, &keys);
    }
    if let Some(mtm) = MainThreadMarker::new() {
        // Otherwise the question can open behind the app in front.
        NSApplication::sharedApplication(mtm).activate();
    }
    let what = if lost == 1 {
        "1 capture".to_owned()
    } else {
        format!("{lost} captures")
    };
    let handle = app.clone();
    app.dialog()
        .message("History does not keep them, so you can't undo this.")
        .title(format!("Close all thumbnails and delete {what}?"))
        .kind(MessageDialogKind::Warning)
        .buttons(MessageDialogButtons::OkCancelCustom(
            "Delete".to_owned(),
            "Cancel".to_owned(),
        ))
        .show(move |agreed| {
            if agreed {
                close_these(&handle, &keys);
            }
        });
}

fn close_these(app: &AppHandle, keys: &[u64]) {
    for key in keys {
        close(app, *key);
    }
}

pub fn count(app: &AppHandle) -> usize {
    app.state::<Thumbnails>().lock().cards.len()
}

/// Removes the thumbnails of a deleted capture.
pub fn forget(app: &AppHandle, id: i64) {
    let thumbnails = app.state::<Thumbnails>();
    let mut stack = thumbnails.lock();
    stack.last_closed = stack.last_closed.filter(|last| *last != id);
    let before = stack.cards.len();
    stack.cards.retain(|card| card.id() != Some(id));
    if stack.cards.len() < before {
        send(app, &stack);
    }
}

/// The corner of the display, without the Dock and the menu bar. The page keeps
/// its cards away from the edges itself, because their shadows need that room.
fn frame(visible: NSRect, size: NSSize, corner: Corner) -> NSRect {
    let width = size.width.min(visible.size.width);
    let height = size.height.min(visible.size.height);
    let left = visible.origin.x;
    let right = visible.origin.x + visible.size.width - width;
    let bottom = visible.origin.y;
    let top = visible.origin.y + visible.size.height - height;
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
        send_pointer(&app, None);
        return Ok(());
    }
    let screen = screen::screen_of(Some(stack.display), mtm).ok_or("no display is connected")?;
    let corner = settings::current(&app).thumbnail_corner;
    let frame = frame(screen.visibleFrame(), NSSize::new(width, height), corner);
    panel.as_panel().setFrame_display(frame, true);
    panel.show();
    // The pointer is at another place in the new frame.
    send_pointer(&app, pointer(&app));
    Ok(())
}

/// A small PNG of the capture.
#[tauri::command(async)]
pub fn capture_preview(app: AppHandle, id: i64) -> Result<Response, String> {
    let png = library::with(&app, |library| library.preview_png(id))?;
    Ok(Response::new(png))
}

/// Tells the page where the pointer is on the thumbnails, from their top left
/// corner. WebKit reports no movement to a window without the keys.
pub fn follow_pointer(app: &AppHandle) {
    let handle = app.clone();
    let elsewhere =
        RcBlock::new(move |_: NonNull<NSEvent>| send_pointer(&handle, pointer(&handle)));
    let handle = app.clone();
    let here = RcBlock::new(move |event: NonNull<NSEvent>| {
        send_pointer(&handle, pointer(&handle));
        event.as_ptr()
    });
    let moves = NSEventMask::MouseMoved | NSEventMask::LeftMouseDragged;
    // The first gets the events of other apps, and the second those of Flick.
    // They stay until Flick ends.
    let monitors = [
        NSEvent::addGlobalMonitorForEventsMatchingMask_handler(moves, &elsewhere),
        // SAFETY: the block returns the event that it got.
        unsafe { NSEvent::addLocalMonitorForEventsMatchingMask_handler(moves, &here) },
    ];
    if monitors.iter().any(Option::is_none) {
        eprintln!("macOS does not say where the pointer is, so thumbnails show no buttons");
    }
}

/// Does nothing while the pointer moves outside the thumbnails.
fn send_pointer(app: &AppHandle, at: Option<Point>) {
    let thumbnails = app.state::<Thumbnails>();
    let mut last = thumbnails
        .pointer
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    if *last == at {
        return;
    }
    *last = at;
    if let Err(error) = app.emit_to(LABEL, POINTER_EVENT, at) {
        eprintln!("could not follow the pointer: {error}");
    }
}

/// `None` if the pointer is not on the thumbnails.
fn pointer(app: &AppHandle) -> Option<Point> {
    let panel = app.get_webview_panel(LABEL).ok()?;
    if !panel.is_visible() {
        return None;
    }
    let frame = panel.as_panel().frame();
    let at = NSEvent::mouseLocation();
    // AppKit counts from the bottom.
    let at = Point {
        x: at.x - frame.origin.x,
        y: frame.origin.y + frame.size.height - at.y,
    };
    at.on(Rect {
        x: 0.0,
        y: 0.0,
        width: frame.size.width,
        height: frame.size.height,
    })
}

/// Writes the file that a drag will carry. Each drag gets its own folder,
/// because an app can still be reading the file of the last one.
fn write_drag(app: &AppHandle, id: i64) -> Result<PathBuf, String> {
    let folder = drag_folder(app)
        .map_err(|e| e.to_string())?
        .join(id.to_string())
        .join(capture::now().to_string());
    fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
    output::save_to(app, id, &folder)
}

fn drag_image(app: &AppHandle, id: i64) -> Result<Vec<u8>, String> {
    let preview = library::with(app, |library| library.preview_png(id))?;
    Picture::decode(&preview)
        .and_then(|preview| preview.fit(DRAG_IMAGE))
        .and_then(|small| small.encode(Format::Png, 2.0))
        .map_err(|e| e.to_string())
}

/// Hands the capture to the system's drag and drop as a file. Returns once the
/// drag is over, and says whether another app took the file.
#[tauri::command]
pub async fn drag_capture(window: WebviewWindow, id: i64) -> Result<bool, String> {
    let app = window.app_handle().clone();
    let file = write_drag(&app, id)?;
    let image = drag_image(&app, id)?;
    let (sender, mut ended) = channel(1);
    let start = move || {
        // The person let go while the file was written.
        if NSEvent::pressedMouseButtons() & 1 == 0 {
            let _ = sender.try_send(false);
            return;
        }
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
    delete_folder(drag_folder(app));
}

/// Removes the files that drags of one capture left behind.
pub fn delete_drags(app: &AppHandle, id: i64) {
    delete_folder(drag_folder(app).map(|folder| folder.join(id.to_string())));
}

fn delete_folder(folder: tauri::Result<PathBuf>) {
    match folder.map(fs::remove_dir_all) {
        Ok(Err(error)) if error.kind() != io::ErrorKind::NotFound => {
            eprintln!("could not remove old drag files: {error}");
        }
        Err(error) => eprintln!("could not remove old drag files: {error}"),
        Ok(_) => {}
    }
}

fn drag_folder(app: &AppHandle) -> tauri::Result<PathBuf> {
    Ok(app.path().app_cache_dir()?.join("drag"))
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
            assert_eq!((frame.origin.y, frame.size.height), (80.0, 970.0));
        }
        let small = NSSize::new(200.0, 100.0);
        assert_eq!(
            frame(visible, small, Corner::TopRight).origin,
            NSPoint::new(-200.0, 950.0)
        );
    }
}
