//! Opens the main window, and shows the Dock icon while it is open.

use tauri::{ActivationPolicy, AppHandle, Manager, Window, WindowEvent};

const MAIN: &str = "main";

/// The Dock icon comes first, because macOS does not focus the windows of an
/// app without one.
pub fn show_main(app: &AppHandle) {
    set_dock_icon(app, ActivationPolicy::Regular);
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
    if window.label() != MAIN {
        return;
    }
    if let WindowEvent::CloseRequested { api, .. } = event {
        api.prevent_close();
        if let Err(error) = window.hide() {
            eprintln!("could not hide the window: {error}");
        }
        set_dock_icon(window.app_handle(), ActivationPolicy::Accessory);
    }
}

fn set_dock_icon(app: &AppHandle, policy: ActivationPolicy) {
    if let Err(error) = app.set_activation_policy(policy) {
        eprintln!("could not change the Dock icon: {error}");
    }
}
