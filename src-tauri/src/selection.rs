//! The frozen screen on which a person selects what to capture.
//!
//! Every display has its own panel. The frozen picture is a native layer below
//! the page, so it is on screen before the page draws anything.

use std::{
    ffi::c_void,
    sync::{Mutex, PoisonError},
    time::Instant,
};

use objc2::{runtime::AnyObject, MainThreadMarker, MainThreadOnly};
use objc2_app_kit::{
    NSAutoresizingMaskOptions, NSScreen, NSUserInterfaceItemIdentification, NSView,
    NSWindowOrderingMode,
};
use objc2_core_graphics::CGImage;
use objc2_foundation::{ns_string, NSNumber};
use serde::Serialize;
use tauri::{
    async_runtime::spawn_blocking, ipc::Response, AppHandle, Emitter, Manager, State, WebviewWindow,
};
use tauri_nspanel::{ManagerExt, PanelLevel};

use crate::{
    clipboard,
    geometry::{Point, Rect},
    panels,
    picture::{Format, Picture},
    screen::{self, Display, Frozen},
    windows,
};

const LABEL: &str = "selection-";
const STARTED_EVENT: &str = "selection-started";

#[derive(Default)]
enum Session {
    #[default]
    Idle,
    /// The displays are being captured.
    Starting,
    Open(Vec<Frozen>),
}

#[derive(Default)]
pub struct Selection(Mutex<Session>);

impl Selection {
    fn replace(&self, session: Session) -> Session {
        std::mem::replace(&mut self.lock(), session)
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Session> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn display(&self, id: u32) -> Option<Frozen> {
        match &*self.lock() {
            Session::Open(displays) => displays.iter().find(|f| f.display.id == id).cloned(),
            Session::Idle | Session::Starting => None,
        }
    }
}

/// What a page needs to draw its display.
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Started {
    /// Pixels per point.
    scale: f64,
    /// Where the pointer is on this display, in points.
    pointer: Option<Point>,
}

impl Started {
    fn on(display: Display) -> Self {
        Started {
            scale: display.scale,
            pointer: screen::pointer().on(display.frame),
        }
    }
}

/// Creates the hidden panels, so that the first capture does not wait for them.
pub fn prepare(app: &AppHandle) -> tauri::Result<()> {
    let Some(mtm) = MainThreadMarker::new() else {
        return Ok(());
    };
    for screen in NSScreen::screens(mtm) {
        if let Some(id) = display_id(&screen) {
            panels::get_or_create(app, &label(id), PanelLevel::ScreenSaver)?;
        }
    }
    Ok(())
}

/// Freezes the screen and shows the selection. A second call while it is open
/// closes it, so that the shortcut always gets a person out.
pub fn start(app: &AppHandle) {
    if !screen::has_permission() {
        windows::show_main(app);
        return;
    }
    let pressed = Instant::now();
    let selection = app.state::<Selection>();
    let mut session = selection.lock();
    match *session {
        Session::Idle => *session = Session::Starting,
        Session::Starting => return,
        Session::Open(_) => {
            drop(session);
            close(app);
            return;
        }
    }
    drop(session);
    let app = app.clone();
    spawn_blocking(move || match screen::freeze() {
        Ok(displays) => {
            let frozen = pressed.elapsed();
            app.state::<Selection>()
                .replace(Session::Open(displays.clone()));
            let handle = app.clone();
            let shown = app.run_on_main_thread(move || {
                if let Err(error) = show(&handle, &displays) {
                    eprintln!("could not show the selection: {error}");
                    close(&handle);
                    return;
                }
                eprintln!(
                    "selection visible after {} ms, {} ms of it to capture",
                    pressed.elapsed().as_millis(),
                    frozen.as_millis()
                );
            });
            if let Err(error) = shown {
                eprintln!("could not show the selection: {error}");
            }
        }
        Err(error) => {
            eprintln!("could not freeze the screen: {error}");
            app.state::<Selection>().replace(Session::Idle);
        }
    });
}

fn show(app: &AppHandle, displays: &[Frozen]) -> tauri::Result<()> {
    let mtm = MainThreadMarker::new().expect("panels are shown on the main thread");
    for screen in NSScreen::screens(mtm) {
        let Some(frozen) = displays
            .iter()
            .find(|frozen| Some(frozen.display.id) == display_id(&screen))
        else {
            continue;
        };
        let label = label(frozen.display.id);
        let panel = panels::get_or_create(app, &label, PanelLevel::ScreenSaver)?;
        panel.as_panel().setFrame_display(screen.frame(), false);
        put_behind_page(&panel.content_view(), &frozen.picture, mtm);
        let started = Started::on(frozen.display);
        let has_pointer = started.pointer.is_some();
        app.emit_to(&label, STARTED_EVENT, started)?;
        panel.show();
        if has_pointer {
            panel.make_key_window();
        }
    }
    Ok(())
}

fn put_behind_page(content: &NSView, picture: &Picture, mtm: MainThreadMarker) {
    remove_picture(content);
    let view = NSView::initWithFrame(NSView::alloc(mtm), content.bounds());
    view.setIdentifier(Some(ns_string!("frozen")));
    view.setAutoresizingMask(
        NSAutoresizingMaskOptions::ViewWidthSizable | NSAutoresizingMaskOptions::ViewHeightSizable,
    );
    view.setWantsLayer(true);
    if let Some(layer) = view.layer() {
        let image: *const CGImage = picture.image();
        // SAFETY: a layer's contents can be a CGImage, and every CGImage is an object.
        unsafe { layer.setContents(Some(&*image.cast::<c_void>().cast::<AnyObject>())) };
    }
    content.addSubview_positioned_relativeTo(&view, NSWindowOrderingMode::Below, None);
}

fn remove_picture(content: &NSView) {
    for view in content.subviews() {
        let is_picture = view
            .identifier()
            .is_some_and(|identifier| identifier.isEqualToString(ns_string!("frozen")));
        if is_picture {
            view.removeFromSuperview();
        }
    }
}

/// Hides every panel and lets go of the pictures.
fn close(app: &AppHandle) -> Vec<Frozen> {
    let session = app.state::<Selection>().replace(Session::Idle);
    let handle = app.clone();
    let hidden = app.run_on_main_thread(move || {
        let labels = handle
            .webview_windows()
            .into_keys()
            .filter(|label| label.starts_with(LABEL));
        for label in labels {
            if let Ok(panel) = handle.get_webview_panel(&label) {
                panel.hide();
                remove_picture(&panel.content_view());
            }
        }
    });
    if let Err(error) = hidden {
        eprintln!("could not hide the selection: {error}");
    }
    match session {
        Session::Open(displays) => displays,
        Session::Idle | Session::Starting => Vec::new(),
    }
}

fn label(display: u32) -> String {
    format!("{LABEL}{display}")
}

fn display_of(window: &WebviewWindow) -> Option<u32> {
    window.label().strip_prefix(LABEL)?.parse().ok()
}

fn display_id(screen: &NSScreen) -> Option<u32> {
    let number = screen
        .deviceDescription()
        .objectForKey(ns_string!("NSScreenNumber"))?;
    Some(number.downcast_ref::<NSNumber>()?.unsignedIntValue())
}

#[tauri::command]
pub fn start_selection(app: AppHandle) {
    start(&app);
}

/// For a page that loaded after the event was sent.
#[tauri::command]
pub fn current_selection(window: WebviewWindow, selection: State<Selection>) -> Option<Started> {
    let frozen = selection.display(display_of(&window)?)?;
    Some(Started::on(frozen.display))
}

/// The frozen picture of this page's display, for the magnifier.
#[tauri::command(async)]
pub fn frozen_picture(
    window: WebviewWindow,
    selection: State<Selection>,
) -> Result<Response, String> {
    let frozen = display_of(&window)
        .and_then(|id| selection.display(id))
        .ok_or("The selection is closed.")?;
    let bytes = frozen
        .picture
        .encode(Format::Bmp, frozen.display.scale)
        .map_err(|e| e.to_string())?;
    Ok(Response::new(bytes))
}

#[tauri::command(async)]
pub fn cancel_selection(app: AppHandle) {
    close(&app);
}

/// `area` is in points, from the top left of the page's display.
#[tauri::command(async)]
pub fn capture_area(window: WebviewWindow, area: Rect) -> Result<(), String> {
    let id = display_of(&window).ok_or("This window has no display.")?;
    let displays = close(window.app_handle());
    let frozen = displays
        .into_iter()
        .find(|frozen| frozen.display.id == id)
        .ok_or("The selection is closed.")?;
    let pixels = area
        .to_pixels(frozen.display.scale, frozen.picture.size())
        .ok_or("The area is empty.")?;
    let png = frozen
        .picture
        .crop(pixels)
        .and_then(|picture| picture.encode(Format::Png, frozen.display.scale))
        .map_err(|e| e.to_string())?;
    clipboard::copy_png(&png).map_err(|e| e.to_string())
}
