//! Flick lives in the menu bar. It starts with no window and no Dock icon, and
//! closing its window only hides it. "Quit Flick" ends the process.

mod canvas;
mod capture;
mod clipboard;
mod countdown;
mod geometry;
mod panels;
mod permission;
mod picture;
mod screen;
mod selection;
mod shortcuts;
mod store;
mod tray;
mod windows;

use tauri::{ActivationPolicy, AppHandle, Manager, RunEvent};

use store::Store;

pub fn run() {
    let mut app = tauri::Builder::default()
        .plugin(tauri_nspanel::init())
        .plugin(shortcuts::plugin())
        .manage(selection::Selection::default())
        .manage(countdown::Countdown::default())
        .invoke_handler(tauri::generate_handler![
            permission::has_screen_permission,
            permission::request_screen_permission,
            permission::restart,
            countdown::cancel_countdown,
            selection::start_capture,
            selection::current_selection,
            selection::frozen_picture,
            selection::cancel_selection,
            selection::finish_selection,
        ])
        .setup(|app| {
            app.manage(Store::open(&app.path().app_data_dir()?)?);
            tray::create(app.handle())?;
            selection::prepare(app.handle())?;
            countdown::prepare(app.handle())?;
            shortcuts::register(app.handle());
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
