//! Captures that stay above other apps as a reference.

use std::sync::{Mutex, MutexGuard, PoisonError};

use objc2::MainThreadMarker;
use objc2_foundation::{NSPoint, NSRect, NSSize};
use serde::Deserialize;
use tauri::{
    async_runtime::channel,
    menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem, Submenu},
    AppHandle, Manager, WebviewWindow, Wry,
};
use tauri_nspanel::{ManagerExt, PanelHandle, PanelLevel};

use crate::{
    backdrop, history,
    library::{self, Record},
    output, panels,
    picture::Picture,
    screen, thumbnails, tray,
};

const LABEL: &str = "pin-";
/// A new pin covers at most this part of the screen.
const LARGEST: f64 = 0.8;
/// Each new pin starts a little lower than the one before, in points.
const STEP: f64 = 24.0;
/// In points, for the longer side.
const SIZES: (f64, f64) = (48.0, 8000.0);
const OPACITIES: [u32; 4] = [100, 75, 50, 25];

struct Pin {
    id: i64,
    /// Height divided by width.
    ratio: f64,
}

/// One entry for each panel. A closed pin leaves `None`, and the next pin uses
/// its panel again.
#[derive(Default)]
pub struct Pins(Mutex<Vec<Option<Pin>>>);

impl Pins {
    fn lock(&self) -> MutexGuard<'_, Vec<Option<Pin>>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// The point of a pin that stays where it is while the size changes.
#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Anchor {
    Center,
    TopLeft,
}

fn first_frame(visible: NSRect, record: &Record, step: f64) -> NSRect {
    let width = f64::from(record.width) / record.scale;
    let height = f64::from(record.height) / record.scale;
    let fit = (visible.size.width * LARGEST / width)
        .min(visible.size.height * LARGEST / height)
        .min(1.0);
    let size = NSSize::new(width * fit, height * fit);
    NSRect::new(
        NSPoint::new(
            visible.origin.x + (visible.size.width - size.width) / 2.0 + step,
            visible.origin.y + (visible.size.height - size.height) / 2.0 - step,
        ),
        size,
    )
}

/// AppKit counts from the bottom left.
fn resized(frame: NSRect, ratio: f64, width: f64, anchor: Anchor) -> NSRect {
    let longer = 1.0_f64.max(ratio);
    let width = width.clamp(SIZES.0 / longer, SIZES.1 / longer);
    let size = NSSize::new(width, width * ratio);
    let (less_width, less_height) = (
        frame.size.width - size.width,
        frame.size.height - size.height,
    );
    let origin = match anchor {
        Anchor::Center => NSPoint::new(
            frame.origin.x + less_width / 2.0,
            frame.origin.y + less_height / 2.0,
        ),
        Anchor::TopLeft => NSPoint::new(frame.origin.x, frame.origin.y + less_height),
    };
    NSRect::new(origin, size)
}

/// Returns once the pin is on screen. The picture is drawn here, so that the
/// main thread, which panels need, does not wait for it.
#[tauri::command]
pub async fn pin_capture(app: AppHandle, id: i64) -> Result<(), String> {
    let record = library::find(&app, id)?;
    let picture = drawn(&app, id)?;
    let (sender, mut shown) = channel(1);
    let handle = app.clone();
    app.run_on_main_thread(move || {
        // The page is gone if nobody listens.
        let _ = sender.try_send(show(&handle, &record, &picture));
    })
    .map_err(|e| e.to_string())?;
    let result = shown.recv().await;
    result.ok_or("The pin could not be shown.")?
}

fn drawn(app: &AppHandle, id: i64) -> Result<Picture, String> {
    library::picture(app, id)?
        .drawn()
        .map_err(|e| e.to_string())
}

fn show(app: &AppHandle, record: &Record, picture: &Picture) -> Result<(), String> {
    let mtm = MainThreadMarker::new().ok_or("not on the main thread")?;
    let pins = app.state::<Pins>();
    let mut pins = pins.lock();
    let index = pins.iter().position(Option::is_none).unwrap_or(pins.len());
    let panel = panels::get_or_create(app, &format!("{LABEL}{index}"), PanelLevel::Floating)
        .map_err(|e| e.to_string())?;

    let screen =
        screen::screen_of(screen::display_with_pointer(), mtm).ok_or("no display is connected")?;
    let step = STEP * pins.iter().flatten().count() as f64;
    let window = panel.as_panel();
    window.setFrame_display(first_frame(screen.visibleFrame(), record, step), true);
    window.setHasShadow(true);
    window.setAlphaValue(1.0);
    window.setIgnoresMouseEvents(false);
    backdrop::show(&panel.content_view(), picture, mtm);
    panel.show();

    let pin = Pin {
        id: record.id,
        ratio: ratio_of(record),
    };
    if index == pins.len() {
        pins.push(Some(pin));
    } else {
        pins[index] = Some(pin);
    }
    tray::refresh(app);
    Ok(())
}

fn ratio_of(record: &Record) -> f64 {
    f64::from(record.height) / f64::from(record.width)
}

/// Shows an edited capture as it is now. The width of its pins stays.
pub fn update(app: &AppHandle, record: &Record) {
    if !shows(app, record.id) {
        return;
    }
    let picture = match drawn(app, record.id) {
        Ok(picture) => picture,
        Err(error) => return eprintln!("could not update the pins: {error}"),
    };
    let (handle, record) = (app.clone(), record.clone());
    let updated = app.run_on_main_thread(move || {
        let Some(mtm) = MainThreadMarker::new() else {
            return;
        };
        let pins = handle.state::<Pins>();
        for (index, pin) in pins.lock().iter_mut().enumerate() {
            let label = format!("{LABEL}{index}");
            let (Some(pin), Ok(panel)) = (pin, handle.get_webview_panel(&label)) else {
                continue;
            };
            if pin.id != record.id {
                continue;
            }
            pin.ratio = ratio_of(&record);
            let window = panel.as_panel();
            let frame = window.frame();
            let frame = resized(frame, pin.ratio, frame.size.width, Anchor::TopLeft);
            window.setFrame_display(frame, true);
            backdrop::show(&panel.content_view(), &picture, mtm);
        }
    });
    if let Err(error) = updated {
        eprintln!("could not update the pins: {error}");
    }
}

#[tauri::command]
pub fn move_pin(window: WebviewWindow, right: f64, down: f64) {
    if let Some((panel, _)) = panel_of(&window) {
        let panel = panel.as_panel();
        let origin = panel.frame().origin;
        panel.setFrameOrigin(NSPoint::new(origin.x + right, origin.y - down));
    }
}

/// Without a width, `factor` changes the current one.
#[tauri::command]
pub fn resize_pin(window: WebviewWindow, width: Option<f64>, factor: Option<f64>, anchor: Anchor) {
    if let Some((panel, index)) = panel_of(&window) {
        let pins = window.state::<Pins>();
        let ratio = pins
            .lock()
            .get(index)
            .and_then(|pin| Some(pin.as_ref()?.ratio));
        let Some(ratio) = ratio else {
            return;
        };
        let panel = panel.as_panel();
        let frame = panel.frame();
        let width = width.unwrap_or(frame.size.width * factor.unwrap_or(1.0));
        panel.setFrame_display(resized(frame, ratio, width, anchor), true);
    }
}

#[tauri::command]
pub fn close_pin(window: WebviewWindow) {
    if let Some((_, index)) = panel_of(&window) {
        close(window.app_handle(), index);
    }
}

#[tauri::command(async)]
pub fn copy_pin(window: WebviewWindow) -> Result<(), String> {
    let app = window.app_handle();
    let id = panel_of(&window).and_then(|(_, index)| id_of(app, index));
    output::copy_capture(app.clone(), id.ok_or("This pin is closed.")?)
}

#[tauri::command]
pub fn open_pin_menu(window: WebviewWindow) -> Result<(), String> {
    let Some((panel, index)) = panel_of(&window) else {
        return Ok(());
    };
    let opacity = (panel.as_panel().alphaValue() * 100.0).round() as u32;
    menu(window.app_handle(), index, opacity)
        .and_then(|menu| window.popup_menu(&menu))
        .map_err(|e| e.to_string())
}

/// The id of each item is `pin-<index>:<action>`.
fn menu(app: &AppHandle, index: usize, opacity: u32) -> tauri::Result<Menu<Wry>> {
    let id = |action: &str| format!("{LABEL}{index}:{action}");
    let item = |action, text| MenuItem::with_id(app, id(action), text, true, None::<&str>);
    let opacities = Submenu::new(app, "Opacity", true)?;
    for percent in OPACITIES {
        opacities.append(&CheckMenuItem::with_id(
            app,
            id(&percent.to_string()),
            format!("{percent}%"),
            true,
            percent == opacity,
            None::<&str>,
        )?)?;
    }
    Menu::with_items(
        app,
        &[
            &item("copy", "Copy")?,
            &item("save", "Save")?,
            &PredefinedMenuItem::separator(app)?,
            &opacities,
            &item("lock", "Lock and Let Clicks Through")?,
            &PredefinedMenuItem::separator(app)?,
            &item("close", "Close")?,
        ],
    )
}

pub fn on_menu_event(app: &AppHandle, item: &str) {
    let Some((label, action)) = item.split_once(':') else {
        return;
    };
    let (Some(index), Ok(panel)) = (index_of(label), app.get_webview_panel(label)) else {
        return;
    };
    match action {
        "copy" | "save" => copy_or_save(app, index, action == "save"),
        "lock" => panel.as_panel().setIgnoresMouseEvents(true),
        "close" => close(app, index),
        percent => {
            if let Ok(percent) = percent.parse::<f64>() {
                panel.as_panel().setAlphaValue(percent / 100.0);
            }
        }
    }
}

/// Off the main thread, because a large capture takes a while to encode.
fn copy_or_save(app: &AppHandle, index: usize, save: bool) {
    let Some(id) = id_of(app, index) else {
        return;
    };
    let app = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let result = if save {
            output::save_capture(app.clone(), id).map(|_| ())
        } else {
            output::copy_capture(app.clone(), id)
        };
        if let Err(error) = result {
            thumbnails::show_notice(&app, error);
        }
    });
}

pub fn unlock_all(app: &AppHandle) {
    let count = app.state::<Pins>().lock().len();
    for index in 0..count {
        if let Ok(panel) = app.get_webview_panel(&format!("{LABEL}{index}")) {
            panel.as_panel().setIgnoresMouseEvents(false);
        }
    }
}

pub fn close_all(app: &AppHandle) {
    let count = app.state::<Pins>().lock().len();
    for index in 0..count {
        close(app, index);
    }
}

fn close(app: &AppHandle, index: usize) {
    if let Ok(panel) = app.get_webview_panel(&format!("{LABEL}{index}")) {
        panel.hide();
        backdrop::remove(&panel.content_view());
    }
    let closed = app
        .state::<Pins>()
        .lock()
        .get_mut(index)
        .and_then(Option::take);
    if let Some(pin) = closed {
        history::release(app, pin.id);
        tray::refresh(app);
    }
}

pub fn any(app: &AppHandle) -> bool {
    app.state::<Pins>().lock().iter().any(Option::is_some)
}

pub fn shows(app: &AppHandle, id: i64) -> bool {
    let pins = app.state::<Pins>();
    let pins = pins.lock();
    pins.iter().flatten().any(|pin| pin.id == id)
}

/// Closes the pins of a deleted capture.
pub fn forget(app: &AppHandle, id: i64) {
    let handle = app.clone();
    let closed = app.run_on_main_thread(move || {
        // In the head of the loop, the lock would last until the loop ends.
        let count = handle.state::<Pins>().lock().len();
        for index in 0..count {
            if id_of(&handle, index) == Some(id) {
                close(&handle, index);
            }
        }
    });
    if let Err(error) = closed {
        eprintln!("could not close the pins: {error}");
    }
}

fn id_of(app: &AppHandle, index: usize) -> Option<i64> {
    let pins = app.state::<Pins>();
    let pins = pins.lock();
    Some(pins.get(index)?.as_ref()?.id)
}

fn panel_of(window: &WebviewWindow) -> Option<(PanelHandle<Wry>, usize)> {
    let index = index_of(window.label())?;
    let panel = window.app_handle().get_webview_panel(window.label()).ok()?;
    Some((panel, index))
}

fn index_of(label: &str) -> Option<usize> {
    label.strip_prefix(LABEL)?.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(x: f64, y: f64, width: f64, height: f64) -> NSRect {
        NSRect::new(NSPoint::new(x, y), NSSize::new(width, height))
    }

    #[test]
    fn a_pin_grows_from_its_center_or_its_top_left_corner() {
        let pin = frame(100.0, 100.0, 200.0, 100.0);
        assert_eq!(
            resized(pin, 0.5, 400.0, Anchor::Center),
            frame(0.0, 50.0, 400.0, 200.0)
        );
        // The top edge is at 200 before and after.
        assert_eq!(
            resized(pin, 0.5, 400.0, Anchor::TopLeft),
            frame(100.0, 0.0, 400.0, 200.0)
        );
    }

    #[test]
    fn a_pin_never_gets_too_small_to_grab() {
        let pin = frame(0.0, 0.0, 100.0, 400.0);
        let small = resized(pin, 4.0, 0.0, Anchor::TopLeft);
        assert_eq!((small.size.width, small.size.height), (12.0, 48.0));
    }
}
