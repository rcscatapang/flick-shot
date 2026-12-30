//! Captures an area again and again while it scrolls, and joins the pictures.

use std::{
    sync::{Mutex, MutexGuard, PoisonError},
    thread,
    time::{Duration, Instant},
};

use objc2_core_foundation::CGPoint;
use objc2_core_graphics::{
    CGEvent, CGEventTapLocation, CGPreflightPostEventAccess, CGRequestPostEventAccess,
    CGScrollEventUnit, CGWarpMouseCursorPosition,
};
use objc2_foundation::ns_string;
use serde::Serialize;
use tauri::{ipc::Response, AppHandle, Emitter, LogicalPosition, LogicalSize, Manager, State};
use tauri_nspanel::{ManagerExt, PanelLevel};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

use crate::{
    canvas::Canvas,
    capture::{self, Capture, CaptureError, Next},
    geometry::{Point, Rect},
    library::Mode,
    panels, permission,
    picture::{Format, Picture, PictureError, Pixels},
    screen::{Camera, Display},
    stitch::{Axis, Joiner, Step},
    thumbnails,
};

const LABEL: &str = "scrolling";
const CHANGED_EVENT: &str = "scrolling-changed";
const STOP_KEY: &str = "Escape";
const PANEL: (f64, f64) = (220.0, 320.0);
const RADIUS: f64 = 18.0;
/// The space between the panel and the area.
const GAP: f64 = 12.0;
/// The longer side of the preview, in pixels.
const PREVIEW_SIZE: usize = 480;

/// The longest side of the joined picture, in pixels.
const LIMIT: usize = 30_000;
/// The width of a scroll bar, in points.
const SCROLLBAR: f64 = 16.0;
/// The time between two pictures.
const PACE: Duration = Duration::from_millis(50);

/// Automatic scrolling moves by this part of the area, so that the pictures
/// overlap.
const SCROLL_PART: f64 = 0.4;
/// Long enough for an app that scrolls smoothly.
const SCROLL_PACE: Duration = Duration::from_millis(300);
/// After this many scrolls without a change, the page is at its end.
const SCROLLS_AT_END: u32 = 4;
/// After this many pictures that do not fit, automatic scrolling gives up.
const LOST_PICTURES: u32 = 8;
/// After this many pictures in a row that macOS did not give, the capture ends
/// with what it has.
const FAILED_PICTURES: u32 = 3;

#[derive(Default)]
pub struct Scrolling(Mutex<Option<Session>>);

struct Session {
    order: Order,
    progress: Progress,
    preview: Vec<u8>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Order {
    Continue,
    Finish,
    Cancel,
}

/// What the panel shows.
#[derive(Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Progress {
    /// In pixels.
    width: usize,
    height: usize,
    /// Grows with each new preview.
    preview: u32,
    /// The last picture does not continue the ones before it.
    lost: bool,
    automatic: bool,
    saving: bool,
}

impl Scrolling {
    fn lock(&self) -> MutexGuard<'_, Option<Session>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn order(&self) -> Order {
        self.lock()
            .as_ref()
            .map_or(Order::Cancel, |session| session.order)
    }

    fn is_automatic(&self) -> bool {
        self.lock()
            .as_ref()
            .is_some_and(|session| session.progress.automatic)
    }
}

/// Blocks until the person stops or the page ends.
pub fn run(app: &AppHandle, display: Display, area: Rect) -> Result<(), CaptureError> {
    *app.state::<Scrolling>().lock() = Some(Session {
        order: Order::Continue,
        progress: Progress::default(),
        preview: Vec::new(),
    });
    let result = capture(app, display, area);
    *app.state::<Scrolling>().lock() = None;
    close(app);
    if let Some(problem) = result? {
        thumbnails::show_notice(app, problem);
    }
    Ok(())
}

/// Returns why the picture ends early, if it does.
fn capture(app: &AppHandle, display: Display, area: Rect) -> Result<Option<String>, CaptureError> {
    let scale = display.scale;
    let camera = Camera::new(display, area)?.ok_or(CaptureError::EmptyArea)?;
    let first = camera.shoot()?;
    let scrollbar = (SCROLLBAR * scale) as usize;
    let mut joiner = Joiner::new(first.pixels()?, scrollbar, LIMIT);
    show_progress(app, &joiner, &first, false)?;
    open(app, display.frame, area)?;

    let Some(end) = follow(
        app,
        &camera,
        &mut joiner,
        &first,
        area.on_desktop(display.frame),
    )?
    else {
        return Ok(None);
    };
    change(app, |progress| progress.saving = true);
    let (width, height) = joiner.size();
    let mut canvas = Canvas::new(width, height, &first)?;
    canvas.set_pixels(&joiner.into_pixels().bytes);
    let capture = Capture {
        picture: canvas.into_picture()?,
        scale,
        mode: Mode::Scrolling,
    };
    capture::deliver(app, &capture, display.id, Next::Nothing)?;
    Ok(match end {
        End::Asked => None,
        End::Lost => Some(format!(
            "The capture stops at {width} × {height} pixels, because the next part did not fit. Scroll more slowly, and select only the part that moves."
        )),
        End::Full => Some(format!(
            "The capture stops at {width} × {height} pixels, which is the longest that Flick makes."
        )),
        End::Failed(error) => Some(format!(
            "The capture stops at {width} × {height} pixels. {error}"
        )),
    })
}

enum End {
    /// The person stopped, or automatic scrolling reached the end of the page.
    Asked,
    Lost,
    Full,
    /// The area could not be captured any more, such as after its display was
    /// disconnected.
    Failed(CaptureError),
}

fn shoot(camera: &Camera) -> Result<Pixels, CaptureError> {
    Ok(camera.shoot()?.pixels()?)
}

/// Joins pictures until there is a reason to stop. `None` if the person
/// cancelled.
fn follow(
    app: &AppHandle,
    camera: &Camera,
    joiner: &mut Joiner,
    first: &Picture,
    area: Rect,
) -> Result<Option<End>, CaptureError> {
    let scrolling = app.state::<Scrolling>();
    let mut scroller = Scroller::new(area);
    let mut lost = 0;
    let mut failed = 0;
    loop {
        let started = Instant::now();
        // Read before the picture is taken, so that the last one is complete.
        let order = scrolling.order();
        if order == Order::Cancel {
            return Ok(None);
        }
        let pixels = match shoot(camera) {
            Ok(pixels) => pixels,
            Err(error) => {
                failed += 1;
                if failed >= FAILED_PICTURES || order == Order::Finish {
                    return Ok(Some(End::Failed(error)));
                }
                thread::sleep(PACE);
                continue;
            }
        };
        failed = 0;
        let size = joiner.size();
        let step = joiner.add(&pixels);
        let was_lost = lost > 0;
        lost = if step == Step::Lost { lost + 1 } else { 0 };
        if joiner.size() != size || was_lost != (lost > 0) {
            // Without a preview, the capture itself can still go on.
            if let Err(error) = show_progress(app, joiner, first, lost > 0) {
                eprintln!("could not show the progress: {error}");
            }
        }
        if step == Step::Full {
            return Ok(Some(End::Full));
        }
        if order == Order::Finish {
            return Ok(Some(if lost > 0 { End::Lost } else { End::Asked }));
        }
        if scrolling.is_automatic() {
            if lost >= LOST_PICTURES {
                return Ok(Some(End::Lost));
            }
            if step == Step::Moved {
                scroller.unanswered = 0;
            }
            if scroller.unanswered >= SCROLLS_AT_END && scroller.is_due() {
                return Ok(Some(End::Asked));
            }
            if lost == 0 && scroller.is_due() {
                scroller.scroll(joiner.axis());
            }
        }
        thread::sleep(PACE.saturating_sub(started.elapsed()));
    }
}

/// Scrolls whatever is below the area.
struct Scroller {
    /// On the whole desktop, in points.
    area: Rect,
    last: Option<Instant>,
    /// Scrolls since the page last moved.
    unanswered: u32,
}

impl Scroller {
    fn new(area: Rect) -> Self {
        Scroller {
            area,
            last: None,
            unanswered: 0,
        }
    }

    fn is_due(&self) -> bool {
        self.last.is_none_or(|last| last.elapsed() >= SCROLL_PACE)
    }

    fn scroll(&mut self, axis: Axis) {
        let center = CGPoint::new(
            self.area.x + self.area.width / 2.0,
            self.area.y + self.area.height / 2.0,
        );
        if self.last.is_none() {
            // macOS scrolls what is below the pointer.
            CGWarpMouseCursorPosition(center);
        }
        let (down, right) = match axis {
            Axis::Down => ((self.area.height * SCROLL_PART) as i32, 0),
            Axis::Right => (0, (self.area.width * SCROLL_PART) as i32),
        };
        let event =
            CGEvent::new_scroll_wheel_event2(None, CGScrollEventUnit::Pixel, 2, -down, -right, 0);
        CGEvent::set_location(event.as_deref(), center);
        CGEvent::post(CGEventTapLocation::HIDEventTap, event.as_deref());
        self.last = Some(Instant::now());
        self.unanswered += 1;
    }
}

fn show_progress(
    app: &AppHandle,
    joiner: &Joiner,
    like: &Picture,
    lost: bool,
) -> Result<(), PictureError> {
    let end = joiner.end();
    let mut canvas = Canvas::new(end.width, end.height, like)?;
    canvas.set_pixels(&end.bytes);
    let preview = canvas
        .into_picture()?
        .fit(PREVIEW_SIZE)?
        .encode(Format::Png, 1.0)?;
    if let Some(session) = app.state::<Scrolling>().lock().as_mut() {
        session.preview = preview;
    }
    let (width, height) = joiner.size();
    change(app, |progress| {
        progress.width = width;
        progress.height = height;
        progress.lost = lost;
        progress.preview += 1;
    });
    Ok(())
}

fn change(app: &AppHandle, action: impl FnOnce(&mut Progress)) {
    let progress = app.state::<Scrolling>().lock().as_mut().map(|session| {
        action(&mut session.progress);
        session.progress.clone()
    });
    if let Err(error) = app.emit_to(LABEL, CHANGED_EVENT, progress) {
        eprintln!("could not show the progress: {error}");
    }
}

fn open(app: &AppHandle, display: Rect, area: Rect) -> tauri::Result<()> {
    let handle = app.clone();
    app.run_on_main_thread(move || {
        if let Err(error) = show_panel(&handle, display, area) {
            eprintln!("could not show the scrolling panel: {error}");
        }
    })?;
    // The app that scrolls has the keys, so only a shortcut can hear Escape.
    let registered = app
        .global_shortcut()
        .on_shortcut(STOP_KEY, |app, _, event| {
            if event.state == ShortcutState::Pressed {
                finish_if_running(app);
            }
        });
    if let Err(error) = registered {
        eprintln!("could not register {STOP_KEY}: {error}");
    }
    Ok(())
}

fn show_panel(app: &AppHandle, display: Rect, area: Rect) -> tauri::Result<()> {
    let panel = panels::get_or_create_quiet(app, LABEL, PanelLevel::ScreenSaver)?;
    if let Some(window) = app.get_webview_window(LABEL) {
        let place = beside(area, display);
        window.set_effects(panels::glass(RADIUS))?;
        window.set_size(LogicalSize::new(PANEL.0, PANEL.1))?;
        window.set_position(LogicalPosition::new(
            display.x + place.x,
            display.y + place.y,
        ))?;
    }
    panel.show();
    Ok(())
}

/// A place for the panel next to the area, or in the corner of the display if
/// there is no room. It never gets into the picture.
fn beside(area: Rect, display: Rect) -> Point {
    let right = area.x + area.width + GAP;
    let left = area.x - GAP - PANEL.0;
    let last = display.width - PANEL.0 - GAP;
    let x = if right <= last {
        right
    } else if left >= GAP {
        left
    } else {
        last
    };
    let lowest = display.height - PANEL.1 - GAP;
    Point {
        x,
        y: area.y.min(lowest),
    }
}

fn close(app: &AppHandle) {
    if app.global_shortcut().is_registered(STOP_KEY) {
        if let Err(error) = app.global_shortcut().unregister(STOP_KEY) {
            eprintln!("could not turn off {STOP_KEY}: {error}");
        }
    }
    let handle = app.clone();
    let hidden = app.run_on_main_thread(move || {
        if let Ok(panel) = handle.get_webview_panel(LABEL) {
            panel.hide();
        }
    });
    if let Err(error) = hidden {
        eprintln!("could not hide the scrolling panel: {error}");
    }
}

/// Returns `false` if nothing is scrolling.
pub fn finish_if_running(app: &AppHandle) -> bool {
    let scrolling = app.state::<Scrolling>();
    let mut session = scrolling.lock();
    let Some(session) = session.as_mut() else {
        return false;
    };
    session.order = Order::Finish;
    true
}

#[tauri::command]
pub fn finish_scrolling(app: AppHandle) {
    finish_if_running(&app);
}

#[tauri::command]
pub fn cancel_scrolling(scrolling: State<Scrolling>) {
    if let Some(session) = scrolling.lock().as_mut() {
        session.order = Order::Cancel;
    }
}

/// macOS lets an app scroll another one only with Accessibility access.
#[tauri::command]
pub fn scroll_automatically(app: AppHandle, automatic: bool) -> Result<(), String> {
    if automatic && !CGPreflightPostEventAccess() && !CGRequestPostEventAccess() {
        permission::open_settings(ns_string!(
            "x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility"
        ));
        return Err("Allow Flick under Accessibility, then try again.".to_owned());
    }
    change(&app, |progress| progress.automatic = automatic);
    Ok(())
}

/// For a page that loaded after the event was sent.
#[tauri::command]
pub fn current_scrolling(scrolling: State<Scrolling>) -> Option<Progress> {
    let session = scrolling.lock();
    session.as_ref().map(|session| session.progress.clone())
}

#[tauri::command]
pub fn scrolling_preview(scrolling: State<Scrolling>) -> Response {
    let session = scrolling.lock();
    Response::new(
        session
            .as_ref()
            .map_or_else(Vec::new, |session| session.preview.clone()),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_panel_is_next_to_the_area_and_on_the_display() {
        let rect = |x, y, width, height| Rect {
            x,
            y,
            width,
            height,
        };
        let display = rect(0.0, 0.0, 1000.0, 800.0);
        let cases = [
            ("right", rect(100.0, 50.0, 400.0, 300.0), (512.0, 50.0)),
            ("left", rect(500.0, 50.0, 480.0, 300.0), (268.0, 50.0)),
            ("no room", rect(0.0, 0.0, 1000.0, 800.0), (768.0, 0.0)),
            ("low", rect(100.0, 700.0, 400.0, 100.0), (512.0, 468.0)),
        ];
        for (name, area, (x, y)) in cases {
            assert_eq!(beside(area, display), Point { x, y }, "{name}");
        }
    }
}
