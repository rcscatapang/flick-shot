//! The frozen screen on which a person selects what to capture.
//!
//! Every display has its own panel. The frozen picture is a native layer below
//! the page, so it is on screen before the page draws anything.

use std::{
    error::Error,
    ptr::NonNull,
    sync::{Mutex, PoisonError},
    time::Instant,
};

use block2::RcBlock;
use objc2::MainThreadMarker;
use objc2_app_kit::{
    NSAppearance, NSAppearanceCustomization, NSAppearanceNameDarkAqua,
    NSApplicationDidChangeScreenParametersNotification, NSScreen, NSWindowAnimationBehavior,
};
use objc2_foundation::{NSNotification, NSNotificationCenter};
use serde::{Deserialize, Serialize};
use tauri::{
    async_runtime::spawn_blocking, ipc::Response, AppHandle, Emitter, Manager, State, WebviewWindow,
};
use tauri_nspanel::{ManagerExt, PanelLevel};

use crate::{
    backdrop,
    capture::{self, CaptureError, LastArea, Next, Target},
    countdown,
    geometry::{Point, Rect},
    panels,
    picture::Format,
    screen::{self, Display, Frozen, Window},
    scrolling, settings, text, thumbnails, windows,
};

const LABEL: &str = "selection-";
const STARTED_EVENT: &str = "selection-started";
const CLOSED_EVENT: &str = "selection-closed";
const CLOSED: &str = "The selection is closed.";

/// What a shortcut or a menu item starts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Tool {
    Area,
    /// Opens the editor with the area.
    Annotate,
    Window,
    Fullscreen,
    LastArea,
    /// Offers every way to capture, and lets the area be changed first.
    All,
    /// Copies the text of an area.
    Text,
    /// Joins an area while it scrolls.
    Scrolling,
}

#[derive(Default)]
enum Session {
    #[default]
    Idle,
    /// The displays are being captured.
    Starting,
    Open(Open),
}

#[derive(Clone)]
struct Open {
    tool: Tool,
    displays: Vec<Frozen>,
    /// From front to back.
    windows: Vec<Window>,
    last_area: Option<LastArea>,
    window_shadow: bool,
    guides: bool,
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

    fn open(&self) -> Option<Open> {
        match &*self.lock() {
            Session::Open(open) => Some(open.clone()),
            Session::Idle | Session::Starting => None,
        }
    }
}

/// What a page needs to draw its display. Positions are in points from the
/// display's top left.
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Started {
    tool: Tool,
    /// Pixels per point.
    scale: f64,
    /// `None` if the pointer is on another display.
    pointer: Option<Point>,
    windows: Vec<WindowArea>,
    last_area: Option<Rect>,
    window_shadow: bool,
    guides: bool,
}

#[derive(Clone, Serialize)]
struct WindowArea {
    id: u32,
    area: Rect,
}

impl Open {
    fn on(&self, display: Display) -> Started {
        let windows = self.windows.iter().map(|window| WindowArea {
            id: window.id,
            area: window.frame.relative_to(display.frame),
        });
        let last_area = self
            .last_area
            .as_ref()
            .filter(|last| last.display == screen::hardware(display.id));
        Started {
            tool: self.tool,
            scale: display.scale,
            pointer: screen::pointer().on(display.frame),
            windows: windows.collect(),
            last_area: last_area.map(|last| last.area),
            window_shadow: self.window_shadow,
            guides: self.guides,
        }
    }

    fn display(&self, id: u32) -> Option<&Frozen> {
        self.displays.iter().find(|frozen| frozen.display.id == id)
    }
}

/// Creates the hidden panels, so that the first capture does not wait for them.
pub fn prepare(app: &AppHandle) -> tauri::Result<()> {
    let Some(mtm) = MainThreadMarker::new() else {
        return Ok(());
    };
    for screen in NSScreen::screens(mtm) {
        if let Some(id) = screen::id_of(&screen) {
            panels::get_or_create(app, &label(id), PanelLevel::ScreenSaver)?;
        }
    }
    Ok(())
}

/// Creates the panel of a display when it is connected, for the same reason.
pub fn follow_displays(app: &AppHandle) {
    let app = app.clone();
    let changed = RcBlock::new(move |_: NonNull<NSNotification>| {
        if let Err(error) = prepare(&app) {
            eprintln!("could not prepare a new display: {error}");
        }
    });
    // SAFETY: AppKit sends this on the main thread, and without a queue the block
    // runs there too. The center keeps the block as long as the app runs.
    unsafe {
        NSNotificationCenter::defaultCenter().addObserverForName_object_queue_usingBlock(
            Some(NSApplicationDidChangeScreenParametersNotification),
            None,
            None,
            &changed,
        );
    }
}

/// Starts a capture. A second call while the selection is open closes it, so
/// that the shortcut always gets a person out. It also ends a scrolling capture.
pub fn start(app: &AppHandle, tool: Tool) {
    if !screen::has_permission() {
        windows::show_main(app);
        return;
    }
    if scrolling::finish_if_running(app) {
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
    spawn_blocking(move || {
        if let Err(error) = freeze_and_continue(&app, tool, pressed) {
            close(&app);
            thumbnails::show_notice(&app, error.to_string());
        }
    });
}

fn freeze_and_continue(
    app: &AppHandle,
    tool: Tool,
    pressed: Instant,
) -> Result<(), Box<dyn Error>> {
    let displays = screen::freeze()?;
    let last_area = capture::last_area(app);
    let direct = match tool {
        Tool::Fullscreen => displays
            .iter()
            .find(|frozen| screen::pointer().on(frozen.display.frame).is_some())
            .map(|frozen| (frozen, Target::Fullscreen)),
        // Falls back to a selection if the display is gone.
        Tool::LastArea => last_area
            .as_ref()
            .and_then(|last| Some((display_of_area(&displays, last)?, last.target()))),
        Tool::Area | Tool::Annotate | Tool::Window | Tool::Text | Tool::Scrolling | Tool::All => {
            None
        }
    };
    if let Some((frozen, target)) = direct {
        app.state::<Selection>().replace(Session::Idle);
        let capture = capture::take(app, frozen, target)?;
        capture::deliver(app, &capture, frozen.display.id, Next::Nothing)?;
        return Ok(());
    }
    let settings = settings::current(app);
    let open = Open {
        tool: if tool == Tool::LastArea {
            Tool::Area
        } else {
            tool
        },
        displays,
        windows: screen::windows(),
        last_area,
        window_shadow: settings.window_shadow,
        guides: settings.show_guides,
    };
    let frozen = pressed.elapsed();
    app.state::<Selection>()
        .replace(Session::Open(open.clone()));
    let handle = app.clone();
    app.run_on_main_thread(move || match show(&handle, &open) {
        Ok(()) => eprintln!(
            "selection visible after {} ms, {} ms of it to capture",
            pressed.elapsed().as_millis(),
            frozen.as_millis()
        ),
        Err(error) => {
            eprintln!("could not show the selection: {error}");
            close(&handle);
        }
    })?;
    Ok(())
}

fn display_of_area<'a>(displays: &'a [Frozen], last: &LastArea) -> Option<&'a Frozen> {
    displays
        .iter()
        .find(|frozen| screen::hardware(frozen.display.id) == last.display)
}

fn show(app: &AppHandle, open: &Open) -> tauri::Result<()> {
    let mtm = MainThreadMarker::new().expect("panels are shown on the main thread");
    for screen in NSScreen::screens(mtm) {
        let Some(frozen) = screen::id_of(&screen).and_then(|id| open.display(id)) else {
            continue;
        };
        let label = label(frozen.display.id);
        let panel = panels::get_or_create(app, &label, PanelLevel::ScreenSaver)?;
        let window = panel.as_panel();
        // macOS zooms a new window in, which would move the whole screen.
        window.setAnimationBehavior(NSWindowAnimationBehavior::None);
        // The screen below is darkened, so the controls on it are always dark.
        // SAFETY: AppKit has this name for as long as it runs.
        let dark = NSAppearance::appearanceNamed(unsafe { NSAppearanceNameDarkAqua });
        window.setAppearance(dark.as_deref());
        window.setFrame_display(screen.frame(), false);
        backdrop::show(&panel.content_view(), &frozen.picture, mtm);
        let started = open.on(frozen.display);
        let has_pointer = started.pointer.is_some();
        app.emit_to(&label, STARTED_EVENT, started)?;
        panel.show();
        if has_pointer {
            panel.make_key_window();
        }
    }
    Ok(())
}

/// Hides every panel and lets go of the pictures.
fn close(app: &AppHandle) -> Option<Open> {
    let session = app.state::<Selection>().replace(Session::Idle);
    let handle = app.clone();
    let hidden = app.run_on_main_thread(move || {
        let labels = handle
            .webview_windows()
            .into_keys()
            .filter(|label| label.starts_with(LABEL));
        for label in labels {
            // The page forgets its area, which would show in the next selection.
            if let Err(error) = handle.emit_to(&label, CLOSED_EVENT, ()) {
                eprintln!("could not clear the selection: {error}");
            }
            if let Ok(panel) = handle.get_webview_panel(&label) {
                panel.hide();
                backdrop::remove(&panel.content_view());
            }
        }
    });
    if let Err(error) = hidden {
        eprintln!("could not hide the selection: {error}");
    }
    match session {
        Session::Open(open) => Some(open),
        Session::Idle | Session::Starting => None,
    }
}

fn label(display: u32) -> String {
    format!("{LABEL}{display}")
}

fn display_of(window: &WebviewWindow) -> Option<u32> {
    window.label().strip_prefix(LABEL)?.parse().ok()
}

/// For a page that loaded after the event was sent.
#[tauri::command]
pub fn current_selection(window: WebviewWindow, selection: State<Selection>) -> Option<Started> {
    let open = selection.open()?;
    let frozen = open.display(display_of(&window)?)?;
    Some(open.on(frozen.display))
}

/// The frozen picture of this page's display, for the magnifier.
#[tauri::command(async)]
pub fn frozen_picture(
    window: WebviewWindow,
    selection: State<Selection>,
) -> Result<Response, String> {
    let open = selection.open().ok_or(CLOSED)?;
    let frozen = display_of(&window)
        .and_then(|id| open.display(id))
        .ok_or(CLOSED)?;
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

/// Closes the selection and captures `target` on the page's display, or the
/// whole display that has the pointer. With a `delay` in seconds, it captures
/// what is on screen after the countdown.
#[tauri::command]
pub async fn finish_selection(
    window: WebviewWindow,
    target: Target,
    delay: u32,
) -> Result<(), String> {
    let app = window.app_handle().clone();
    let display = display_of(&window).ok_or(CLOSED)?;
    spawn_blocking(move || {
        if let Err(error) = finish(&app, display, target, delay) {
            thumbnails::show_notice(&app, error.to_string());
        }
    })
    .await
    .map_err(|e| e.to_string())
}

fn finish(app: &AppHandle, id: u32, target: Target, delay: u32) -> Result<(), CaptureError> {
    let id = match target {
        // The page with the keys can be on another display than the pointer.
        Target::Fullscreen => screen::display_with_pointer().unwrap_or(id),
        Target::Area { .. } | Target::Window { .. } => id,
    };
    let open = close(app).ok_or(CaptureError::NoDisplay)?;
    let frozen = open.display(id).ok_or(CaptureError::NoDisplay)?;
    if let (Tool::Scrolling, Target::Area { area }) = (open.tool, target) {
        let display = frozen.display;
        // The frozen pictures are large, and scrolling can take minutes.
        drop(open);
        return scrolling::run(app, display, area);
    }
    if let (Tool::Text, Target::Area { area }) = (open.tool, target) {
        let picture = &frozen.picture;
        let pixels = area.to_pixels(frozen.display.scale, picture.size());
        let area = picture.crop(pixels.ok_or(CaptureError::EmptyArea)?)?;
        return Ok(text::copy(app, &area)?);
    }
    let next = if open.tool == Tool::Annotate {
        Next::Annotate
    } else {
        Next::Nothing
    };
    if delay == 0 {
        return capture::deliver(app, &capture::take(app, frozen, target)?, id, next);
    }
    if !countdown::run(app, frozen.display.frame, delay) {
        return Ok(());
    }
    let displays = screen::freeze()?;
    let frozen = displays
        .iter()
        .find(|frozen| frozen.display.id == id)
        .ok_or(CaptureError::NoDisplay)?;
    capture::deliver(app, &capture::take(app, frozen, target)?, id, next)
}
