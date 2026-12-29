//! The menu bar icon and its menu.

use tauri::{
    image::Image,
    menu::{Menu, MenuItem, PredefinedMenuItem},
    tray::TrayIconBuilder,
    AppHandle,
};

use crate::{selection, windows};

pub fn create(app: &AppHandle) -> tauri::Result<()> {
    let menu = Menu::with_items(
        app,
        &[
            &MenuItem::with_id(app, "capture-area", "Capture Area", true, None::<&str>)?,
            &PredefinedMenuItem::separator(app)?,
            &MenuItem::with_id(app, "open", "Open Flick", true, None::<&str>)?,
            &PredefinedMenuItem::separator(app)?,
            &MenuItem::with_id(app, "quit", "Quit Flick", true, None::<&str>)?,
        ],
    )?;

    TrayIconBuilder::with_id("main-tray")
        .tooltip("Flick")
        // A template icon is drawn in one color to match the menu bar.
        .icon_templated(Image::from_bytes(include_bytes!("../icons/tray@2x.png"))?)
        .menu(&menu)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "capture-area" => selection::start(app),
            "open" => windows::show_main(app),
            "quit" => app.exit(0),
            _ => {}
        })
        .build(app)?;
    Ok(())
}
