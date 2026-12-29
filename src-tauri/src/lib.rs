//! Flick lives in the menu bar. It starts with no window and no Dock icon, and
//! closing its window only hides it. "Quit Flick" ends the process.

mod backdrop;
mod canvas;
mod capture;
mod clipboard;
mod countdown;
mod editor;
mod export;
mod flick_file;
mod geometry;
mod history;
mod instance;
mod library;
mod output;
mod panels;
mod permission;
mod picture;
mod pins;
mod presets;
mod quit;
mod screen;
mod scrolling;
mod selection;
mod settings;
mod shortcuts;
mod stitch;
mod store;
mod text;
mod thumbnails;
mod tray;
mod windows;

use std::{io, process};

use tauri::{ActivationPolicy, AppHandle, Manager, RunEvent};

use instance::Instance;
use store::Store;

pub fn run() {
    let mut app = tauri::Builder::default()
        .plugin(tauri_nspanel::init())
        .plugin(shortcuts::plugin())
        .plugin(tauri_plugin_autostart::Builder::new().build())
        .plugin(tauri_plugin_dialog::init())
        // Flick starts in the background, also at login.
        .activate_ignoring_other_apps(false)
        .manage(selection::Selection::default())
        .manage(countdown::Countdown::default())
        .manage(scrolling::Scrolling::default())
        .manage(thumbnails::Thumbnails::default())
        .manage(pins::Pins::default())
        .manage(flick_file::Waiting::default())
        .manage(presets::Pending::default())
        .manage(quit::Quitting::default())
        .on_menu_event(|app, event| pins::on_menu_event(app, event.id.as_ref()))
        .invoke_handler(tauri::generate_handler![
            permission::has_screen_permission,
            permission::request_screen_permission,
            permission::restart,
            countdown::cancel_countdown,
            scrolling::finish_scrolling,
            scrolling::cancel_scrolling,
            scrolling::scroll_automatically,
            scrolling::current_scrolling,
            scrolling::scrolling_preview,
            selection::current_selection,
            selection::frozen_picture,
            selection::cancel_selection,
            selection::finish_selection,
            settings::get_settings,
            settings::update_settings,
            settings::set_shortcut,
            settings::pause_shortcuts,
            settings::get_launch_at_login,
            settings::set_launch_at_login,
            editor::open_editor,
            editor::load_edit,
            editor::original_picture,
            editor::save_edit,
            editor::pick_color,
            editor::background_image,
            flick_file::save_flick_file,
            flick_file::open_flick_file,
            presets::preset_applied,
            history::list_captures,
            history::delete_capture,
            history::delete_all_captures,
            quit::stay_open,
            pins::pin_capture,
            pins::move_pin,
            pins::resize_pin,
            pins::close_pin,
            pins::copy_pin,
            pins::open_pin_menu,
            text::copy_capture_text,
            text::copy_text,
            text::open_link,
            thumbnails::thumbnails,
            thumbnails::close_thumbnail,
            thumbnails::fit_thumbnails,
            thumbnails::capture_preview,
            thumbnails::copy_capture,
            thumbnails::save_capture,
            thumbnails::pointer_on_thumbnails,
            thumbnails::prepare_drag,
            thumbnails::drag_capture,
        ])
        .setup(|app| {
            app.manage(Store::open(&app.path().app_data_dir()?)?);
            settings::load(app.handle())?;
            tray::create(app.handle())?;
            selection::prepare(app.handle())?;
            selection::follow_displays(app.handle());
            quit::listen(app.handle());
            countdown::prepare(app.handle())?;
            thumbnails::prepare(app.handle())?;
            shortcuts::register(app.handle());
            flick_file::open_waiting(app.handle());
            clean_up(app.handle());
            if let Err(error) = settings::update_login_item(app.handle()) {
                eprintln!("could not update the login item: {error}");
            }
            Ok(())
        })
        .on_window_event(windows::on_event)
        .build(tauri::generate_context!())
        .expect("error while building tauri application");
    app.set_activation_policy(ActivationPolicy::Accessory);
    // Before `run`, which opens the database and registers the shortcuts.
    let instance = app
        .path()
        .app_data_dir()
        .map_err(io::Error::other)
        .and_then(|folder| Instance::claim(&folder))
        .expect("error while opening the app's folder");
    let Some(instance) = instance else {
        instance::say_already_running();
        process::exit(1);
    };
    app.manage(instance);
    app.run(on_run_event);
}

/// In the background, because a long history takes a while.
fn clean_up(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        thumbnails::clear_drags(&app);
        history::delete_leftovers(&app);
        history::delete_old(&app);
    });
}

fn on_run_event(app: &AppHandle, event: RunEvent) {
    match event {
        // The user opened the app again while it was running.
        RunEvent::Reopen { .. } => windows::show_main(app),
        RunEvent::Opened { urls } => flick_file::open_urls(app, &urls),
        RunEvent::Exit => app.state::<Instance>().release(),
        _ => {}
    }
}
