//! The menu bar icon and its menu.

use tauri::{
    image::Image,
    menu::{Menu, MenuItem, PredefinedMenuItem},
    tray::TrayIconBuilder,
    AppHandle, Wry,
};

use crate::{
    pins,
    quit::{self, End},
    selection::{self, Tool},
    thumbnails, windows,
};

const CAPTURES: [(&str, &str, Tool); 7] = [
    ("capture-all", "All Capture Modes…", Tool::All),
    ("capture-area", "Capture Area", Tool::Area),
    ("capture-window", "Capture Window", Tool::Window),
    ("capture-fullscreen", "Capture Fullscreen", Tool::Fullscreen),
    ("capture-last-area", "Capture Last Area", Tool::LastArea),
    ("capture-scrolling", "Scrolling Capture", Tool::Scrolling),
    ("copy-text", "Copy Text From Area", Tool::Text),
];

pub fn create(app: &AppHandle) -> tauri::Result<()> {
    let item = |id, text| MenuItem::with_id(app, id, text, true, None::<&str>);
    let menu = Menu::new(app)?;
    for (id, text, _) in CAPTURES {
        menu.append(&item(id, text)?)?;
    }
    menu.append(&PredefinedMenuItem::separator(app)?)?;
    menu.append(&item("restore-thumbnail", "Restore Last Thumbnail")?)?;
    menu.append(&item("unlock-pins", "Unlock Pins")?)?;
    menu.append(&item("close-pins", "Close All Pins")?)?;
    menu.append(&PredefinedMenuItem::separator(app)?)?;
    menu.append(&item("open", "Show Captures")?)?;
    menu.append(&item("settings", "Settings…")?)?;
    menu.append(&PredefinedMenuItem::separator(app)?)?;
    menu.append(&item("quit", "Quit Flick")?)?;

    TrayIconBuilder::with_id("main-tray")
        .tooltip("Flick")
        // A template icon is drawn in one color to match the menu bar.
        .icon_templated(Image::from_bytes(include_bytes!("../icons/tray@2x.png"))?)
        .menu(&menu)
        .on_menu_event(|app, event| on_menu_event(app, event.id.as_ref()))
        .build(app)?;
    Ok(())
}

fn on_menu_event(app: &AppHandle<Wry>, id: &str) {
    if let Some((_, _, tool)) = CAPTURES.iter().find(|(capture, _, _)| *capture == id) {
        selection::start(app, *tool);
        return;
    }
    match id {
        "restore-thumbnail" => thumbnails::restore_last(app),
        "unlock-pins" => pins::unlock_all(app),
        "close-pins" => pins::close_all(app),
        "open" => windows::show_main(app),
        "settings" => windows::show_settings(app),
        "quit" => quit::start(app, End::Quit),
        _ => {}
    }
}
