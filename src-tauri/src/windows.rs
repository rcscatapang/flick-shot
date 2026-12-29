//! The normal windows. The Dock icon shows while one of them is open.

use tauri::{ActivationPolicy, AppHandle, Manager, Window, WindowEvent};

use crate::{editor, history, quit};

const MAIN: &str = "main";

/// The Dock icon comes first, because macOS does not focus the windows of an
/// app without one.
pub fn show_main(app: &AppHandle) {
    show_dock_icon(app);
    if let Err(error) = open_main(app) {
        eprintln!("could not open the window: {error}");
    }
}

fn open_main(app: &AppHandle) -> tauri::Result<()> {
    let window = app
        .get_webview_window(MAIN)
        .ok_or(tauri::Error::WindowNotFound)?;
    window.show()?;
    window.unminimize()?;
    window.set_focus()
}

pub fn on_event(window: &Window, event: &WindowEvent) {
    match event {
        // The window stays hidden, so that it opens at once the next time.
        WindowEvent::CloseRequested { api, .. } if window.label() == MAIN => {
            api.prevent_close();
            if let Err(error) = window.hide() {
                eprintln!("could not hide the window: {error}");
            }
            hide_dock_icon_if_unused(window);
        }
        WindowEvent::Destroyed => {
            hide_dock_icon_if_unused(window);
            release_capture(window);
            quit::go_on(window.app_handle(), window.label());
        }
        _ => {}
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
        let is_normal = label == MAIN || label.starts_with(editor::LABEL);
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
