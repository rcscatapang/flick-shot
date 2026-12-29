//! Flick lives in the menu bar. It starts with no window and no Dock icon, and
//! closing its window only hides it. "Quit Flick" ends the process.

mod tray;
mod windows;

use tauri::{ActivationPolicy, AppHandle, RunEvent};

pub fn run() {
    let mut app = tauri::Builder::default()
        .setup(|app| {
            tray::create(app.handle())?;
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
    if let RunEvent::Reopen {
        has_visible_windows: false,
        ..
    } = event
    {
        windows::show_main(app);
    }
}
