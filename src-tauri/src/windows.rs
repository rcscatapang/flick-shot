//! The normal windows. The Dock icon shows while one of them is open.

use objc2_app_kit::NSWindow;
use objc2_foundation::ns_string;
use tauri::{
    window::{Effect, EffectsBuilder},
    ActivationPolicy, AppHandle, LogicalPosition, Manager, TitleBarStyle, WebviewUrl,
    WebviewWindow, WebviewWindowBuilder, Window, WindowEvent, Wry,
};

use crate::{editor, history, quit};

const MAIN: &str = "main";
const SETTINGS: &str = "settings";
const ABOUT: &str = "about";
/// In points. The height fits the longest page of the settings.
const SETTINGS_SIZE: (f64, f64) = (580.0, 536.0);
const ABOUT_SIZE: (f64, f64) = (320.0, 216.0);

/// The Dock icon comes first, because macOS does not focus the windows of an
/// app without one.
pub fn show_main(app: &AppHandle) {
    show_dock_icon(app);
    if let Err(error) = open_main(app) {
        eprintln!("could not open the window: {error}");
    }
}

/// Creates the window each time, because a hidden page keeps its memory.
fn open_main(app: &AppHandle) -> tauri::Result<()> {
    let window = match app.get_webview_window(MAIN) {
        Some(window) => window,
        None => create_main(app)?,
    };
    window.show()?;
    window.unminimize()?;
    window.set_focus()
}

fn create_main(app: &AppHandle) -> tauri::Result<WebviewWindow> {
    let windows = &app.config().app.windows;
    let config = windows
        .iter()
        .find(|window| window.label == MAIN)
        .ok_or(tauri::Error::WindowNotFound)?;
    let window = WebviewWindowBuilder::from_config(app, config)?.build()?;
    // SAFETY: Tauri returns the window's NSWindow, and this is the main thread.
    let native = unsafe { &*window.ns_window()?.cast::<NSWindow>() };
    // macOS saves the size and the position under this name.
    native.setFrameUsingName(ns_string!("main"));
    native.setFrameAutosaveName(ns_string!("main"));
    Ok(window)
}

/// A page that also draws the title bar. The buttons of macOS stay on top of it.
pub fn with_own_title_bar<'a>(
    app: &'a AppHandle,
    label: &str,
) -> WebviewWindowBuilder<'a, Wry, AppHandle> {
    WebviewWindowBuilder::new(app, label, WebviewUrl::App("index.html".into()))
        .title_bar_style(TitleBarStyle::Overlay)
        .hidden_title(true)
        .traffic_light_position(LogicalPosition::new(20.0, 28.0))
}

pub fn show_settings(app: &AppHandle) {
    show_dock_icon(app);
    if let Err(error) = open_fixed_window(app, SETTINGS, "Settings", SETTINGS_SIZE) {
        eprintln!("could not open the settings: {error}");
    }
}

pub fn show_about(app: &AppHandle) {
    show_dock_icon(app);
    if let Err(error) = open_fixed_window(app, ABOUT, "About Flick", ABOUT_SIZE) {
        eprintln!("could not open About: {error}");
    }
}

/// A window with one size. There is only one per label.
fn open_fixed_window(
    app: &AppHandle,
    label: &str,
    title: &str,
    (width, height): (f64, f64),
) -> tauri::Result<()> {
    if let Some(window) = app.get_webview_window(label) {
        window.unminimize()?;
        return window.set_focus();
    }
    with_own_title_bar(app, label)
        .title(title)
        .inner_size(width, height)
        .resizable(false)
        .maximizable(false)
        .minimizable(false)
        .transparent(true)
        .effects(
            EffectsBuilder::new()
                .effect(Effect::WindowBackground)
                .build(),
        )
        .center()
        .build()?
        .set_focus()
}

/// Not `async`, because a window has to be built on the main thread.
#[tauri::command]
pub fn open_settings(app: AppHandle) {
    show_settings(&app);
}

pub fn on_event(window: &Window, event: &WindowEvent) {
    if let WindowEvent::Destroyed = event {
        hide_dock_icon_if_unused(window);
        release_capture(window);
        quit::go_on(window.app_handle(), window.label());
    }
}

/// The label of an editor ends with the id of its capture.
fn release_capture(closed: &Window) {
    let id = closed.label().strip_prefix(editor::LABEL);
    let Some(id) = id.and_then(|id| id.parse().ok()) else {
        return;
    };
    // The window is still in the list until this event is over.
    let app = closed.app_handle().clone();
    tauri::async_runtime::spawn_blocking(move || history::release(&app, id));
}

fn hide_dock_icon_if_unused(closed: &Window) {
    let app = closed.app_handle();
    let used = app.webview_windows().into_iter().any(|(label, window)| {
        let is_normal =
            [MAIN, SETTINGS, ABOUT].contains(&label.as_str()) || label.starts_with(editor::LABEL);
        // A window that cannot answer is already gone.
        is_normal && label != closed.label() && window.is_visible().unwrap_or(false)
    });
    if !used {
        set_dock_icon(app, ActivationPolicy::Accessory);
    }
}

pub fn show_dock_icon(app: &AppHandle) {
    set_dock_icon(app, ActivationPolicy::Regular);
}

fn set_dock_icon(app: &AppHandle, policy: ActivationPolicy) {
    if let Err(error) = app.set_activation_policy(policy) {
        eprintln!("could not change the Dock icon: {error}");
    }
}
