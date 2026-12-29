//! Flick lives in the menu bar. It starts with no window and no Dock icon, and
//! closing its window only hides it. "Quit Flick" ends the process.

mod clipboard;
mod geometry;
mod panels;
mod permission;
mod picture;
mod screen;
mod selection;
mod shortcuts;
mod tray;
mod windows;

use tauri::{ActivationPolicy, AppHandle, RunEvent};

pub fn run() {
    let mut app = tauri::Builder::default()
        .plugin(tauri_nspanel::init())
        .plugin(shortcuts::plugin())
        .manage(selection::Selection::default())
        .invoke_handler(tauri::generate_handler![
            permission::has_screen_permission,
            permission::request_screen_permission,
            permission::restart,
            selection::start_selection,
            selection::current_selection,
            selection::frozen_picture,
            selection::cancel_selection,
            selection::capture_area,
        ])
        .setup(|app| {
            tray::create(app.handle())?;
            selection::prepare(app.handle())?;
            if let Err(error) = shortcuts::register(app.handle()) {
                eprintln!("could not register the shortcut: {error}");
            }
            Ok(())
        })
        .on_window_event(windows::on_event)
        .build(tauri::generate_context!())
        .expect("error while building tauri application");
    app.set_activation_policy(ActivationPolicy::Accessory);
    app.run(on_run_event);
}

fn on_run_event(app: &AppHandle, event: RunEvent) {
    // The user opened the app again while it was running.
    if let RunEvent::Reopen { .. } = event {
        windows::show_main(app);
    }
}
