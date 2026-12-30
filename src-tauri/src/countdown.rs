//! Counts down in a corner before a capture, so that a menu or a hover state can
//! be opened first.

use std::{
    sync::atomic::{AtomicBool, AtomicU32, Ordering},
    thread,
    time::Duration,
};

use tauri::{AppHandle, Emitter, LogicalPosition, LogicalSize, Manager, State};
use tauri_nspanel::{ManagerExt, PanelLevel};

use crate::{geometry::Rect, panels};

const LABEL: &str = "countdown";
const TICK_EVENT: &str = "countdown-tick";
const SIZE: f64 = 120.0;
const MARGIN: f64 = 48.0;
const STEP: Duration = Duration::from_millis(100);

#[derive(Default)]
pub struct Countdown {
    cancelled: AtomicBool,
    /// In seconds.
    left: AtomicU32,
}

/// Blocks for `seconds`. Returns `false` if the person clicked the countdown.
pub fn run(app: &AppHandle, display: Rect, seconds: u32) -> bool {
    let countdown = app.state::<Countdown>();
    countdown.cancelled.store(false, Ordering::Relaxed);
    on_main_thread(app, move |app| show(app, display));
    for left in (1..=seconds).rev() {
        countdown.left.store(left, Ordering::Relaxed);
        if let Err(error) = app.emit_to(LABEL, TICK_EVENT, left) {
            eprintln!("could not show the countdown: {error}");
        }
        for _ in 0..10 {
            thread::sleep(STEP);
            if countdown.cancelled.load(Ordering::Relaxed) {
                on_main_thread(app, hide);
                return false;
            }
        }
    }
    on_main_thread(app, hide);
    true
}

fn on_main_thread(
    app: &AppHandle,
    action: impl FnOnce(&AppHandle) -> tauri::Result<()> + Send + 'static,
) {
    let handle = app.clone();
    let sent = app.run_on_main_thread(move || {
        if let Err(error) = action(&handle) {
            eprintln!("could not change the countdown: {error}");
        }
    });
    if let Err(error) = sent {
        eprintln!("could not change the countdown: {error}");
    }
}

fn show(app: &AppHandle, display: Rect) -> tauri::Result<()> {
    let panel = panels::get_or_create(app, LABEL, PanelLevel::ScreenSaver)?;
    if let Some(window) = app.get_webview_window(LABEL) {
        window.set_effects(panels::glass(SIZE / 2.0))?;
        window.set_size(LogicalSize::new(SIZE, SIZE))?;
        window.set_position(LogicalPosition::new(
            display.x + (display.width - SIZE) / 2.0,
            display.y + display.height - SIZE - MARGIN,
        ))?;
    }
    panel.show();
    Ok(())
}

fn hide(app: &AppHandle) -> tauri::Result<()> {
    if let Ok(panel) = app.get_webview_panel(LABEL) {
        panel.hide();
    }
    Ok(())
}

/// For a page that loaded after the event was sent.
#[tauri::command]
pub fn current_countdown(countdown: State<Countdown>) -> u32 {
    countdown.left.load(Ordering::Relaxed)
}

#[tauri::command]
pub fn cancel_countdown(app: AppHandle) {
    app.state::<Countdown>()
        .cancelled
        .store(true, Ordering::Relaxed);
}
