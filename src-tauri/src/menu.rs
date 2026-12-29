//! The menus at the top of the screen, which show while a window is open.

use tauri::{
    menu::{AboutMetadata, Menu, MenuItem, PredefinedMenuItem, Submenu, WINDOW_SUBMENU_ID},
    AppHandle, Wry,
};
use tauri_plugin_dialog::DialogExt;

use crate::{flick_file, thumbnails, windows};

const SETTINGS: &str = "settings";
const OPEN_FILE: &str = "open-file";
const SHOW_CAPTURES: &str = "show-captures";

pub fn create(app: &AppHandle) -> tauri::Result<Menu<Wry>> {
    let item = |id, text, keys| MenuItem::with_id(app, id, text, true, Some(keys));
    let separator = || PredefinedMenuItem::separator(app);
    let about = AboutMetadata {
        version: Some(app.package_info().version.to_string()),
        ..Default::default()
    };
    Menu::with_items(
        app,
        &[
            &Submenu::with_items(
                app,
                "Flick",
                true,
                &[
                    &PredefinedMenuItem::about(app, None, Some(about))?,
                    &separator()?,
                    &item(SETTINGS, "Settings…", "Command+,")?,
                    &separator()?,
                    &PredefinedMenuItem::services(app, None)?,
                    &separator()?,
                    &PredefinedMenuItem::hide(app, None)?,
                    &PredefinedMenuItem::hide_others(app, None)?,
                    &PredefinedMenuItem::show_all(app, None)?,
                    &separator()?,
                    &PredefinedMenuItem::quit(app, None)?,
                ],
            )?,
            &Submenu::with_items(
                app,
                "File",
                true,
                &[
                    &item(OPEN_FILE, "Open…", "Command+O")?,
                    &separator()?,
                    &PredefinedMenuItem::close_window(app, None)?,
                ],
            )?,
            &Submenu::with_items(
                app,
                "Edit",
                true,
                &[
                    &PredefinedMenuItem::undo(app, None)?,
                    &PredefinedMenuItem::redo(app, None)?,
                    &separator()?,
                    &PredefinedMenuItem::cut(app, None)?,
                    &PredefinedMenuItem::copy(app, None)?,
                    &PredefinedMenuItem::paste(app, None)?,
                    &PredefinedMenuItem::select_all(app, None)?,
                ],
            )?,
            &Submenu::with_id_and_items(
                app,
                WINDOW_SUBMENU_ID,
                "Window",
                true,
                &[
                    &PredefinedMenuItem::minimize(app, None)?,
                    &PredefinedMenuItem::maximize(app, None)?,
                    &PredefinedMenuItem::fullscreen(app, None)?,
                    &separator()?,
                    &item(SHOW_CAPTURES, "Captures", "Command+Shift+H")?,
                ],
            )?,
        ],
    )
}

pub fn on_event(app: &AppHandle, id: &str) {
    match id {
        SETTINGS => windows::show_settings(app),
        OPEN_FILE => choose_file(app),
        SHOW_CAPTURES => windows::show_main(app),
        _ => {}
    }
}

fn choose_file(app: &AppHandle) {
    let handle = app.clone();
    app.dialog()
        .file()
        .add_filter("Flick file", &["flick"])
        .pick_file(move |chosen| {
            let Some(chosen) = chosen else { return };
            match chosen.into_path() {
                Ok(path) => flick_file::open_all(&handle, vec![path]),
                Err(error) => thumbnails::show_notice(&handle, error.to_string()),
            }
        });
}
