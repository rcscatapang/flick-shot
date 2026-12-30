//! The menu bar icon and its menu.

use std::{
    collections::BTreeMap,
    io,
    sync::{Mutex, MutexGuard, PoisonError},
};

use tauri::{
    image::Image,
    menu::{IsMenuItem, Menu, MenuItem, PredefinedMenuItem, Submenu},
    tray::TrayIconBuilder,
    AppHandle, Manager, Wry,
};

use crate::{
    pins,
    quit::{self, End},
    selection::{self, Tool},
    settings, thumbnails, windows,
};

const ID: &str = "main-tray";
const RESTORE: &str = "restore-thumbnail";
const SETTINGS: &str = "settings";
const ABOUT: &str = "about";

type Capture = (&'static str, &'static str, Tool);

/// Both lists are in the order of the default shortcuts.
const CAPTURES: [Capture; 4] = [
    ("capture-fullscreen", "Capture Fullscreen", Tool::Fullscreen),
    ("capture-area", "Capture Area", Tool::Area),
    ("capture-all", "All Capture Modes…", Tool::All),
    ("capture-window", "Capture Window", Tool::Window),
];
const MORE_CAPTURES: [Capture; 4] = [
    (
        "capture-annotate",
        "Capture Area and Annotate",
        Tool::Annotate,
    ),
    ("capture-last-area", "Capture Last Area", Tool::LastArea),
    ("capture-scrolling", "Scrolling Capture", Tool::Scrolling),
    ("copy-text", "Copy Text From Area", Tool::Text),
];

/// The parts of the menu that change while Flick runs.
struct Parts {
    menu: Menu<Wry>,
    /// Only in the menu while there is more than one thumbnail.
    close_thumbnails: MenuItem<Wry>,
    /// Only in the menu while there is a pin.
    pins: Submenu<Wry>,
}

struct TrayMenu(Mutex<Parts>);

impl TrayMenu {
    fn lock(&self) -> MutexGuard<'_, Parts> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

pub fn create(app: &AppHandle) -> tauri::Result<()> {
    let parts = build_menu(app)?;
    TrayIconBuilder::with_id(ID)
        .tooltip("Flick")
        // A template icon is drawn in one color to match the menu bar.
        .icon_templated(Image::from_bytes(include_bytes!("../icons/tray@2x.png"))?)
        .menu(&parts.menu)
        .on_menu_event(|app, event| on_menu_event(app, event.id.as_ref()))
        .build(app)?;
    app.manage(TrayMenu(Mutex::new(parts)));
    Ok(())
}

/// Shows the shortcuts from the settings in a new menu. An item of the old one
/// cannot lose its keys, because `set_accelerator(None)` does nothing on macOS.
/// Runs on the main thread, where nothing else changes the menu.
pub fn show_shortcuts(app: &AppHandle) {
    if let Err(error) = replace_menu(app) {
        eprintln!("could not show the shortcuts in the menu: {error}");
    }
}

fn replace_menu(app: &AppHandle) -> tauri::Result<()> {
    let tray = app.tray_by_id(ID).ok_or_else(|| missing(ID))?;
    let parts = build_menu(app)?;
    tray.set_menu(Some(parts.menu.clone()))?;
    *app.state::<TrayMenu>().lock() = parts;
    show_what_applies(app)
}

/// Offers to close thumbnails and pins only while there are some.
pub fn refresh(app: &AppHandle) {
    let app = app.clone();
    // Not right here, because the caller can hold a lock that this needs.
    tauri::async_runtime::spawn(async move {
        let handle = app.clone();
        report(app.run_on_main_thread(move || report(show_what_applies(&handle))));
    });
}

fn report(updated: tauri::Result<()>) {
    if let Err(error) = updated {
        eprintln!("could not update the menu: {error}");
    }
}

fn show_what_applies(app: &AppHandle) -> tauri::Result<()> {
    let several = thumbnails::count(app) > 1;
    let tray = app.state::<TrayMenu>();
    let parts = tray.lock();
    let menu = &parts.menu;
    let after_restore = position(menu, RESTORE)? + 1;
    set_shown(menu, &parts.close_thumbnails, after_restore, several)?;
    // A separator is between the pins and the settings.
    let before_settings = position(menu, SETTINGS)?.saturating_sub(1);
    set_shown(menu, &parts.pins, before_settings, pins::any(app))
}

fn position(menu: &Menu<Wry>, id: &str) -> tauri::Result<usize> {
    let items = menu.items()?;
    let found = items.iter().position(|item| item.id() == id);
    Ok(found.ok_or_else(|| missing(id))?)
}

fn missing(id: &str) -> io::Error {
    io::Error::other(format!("there is no {id}"))
}

fn set_shown(
    menu: &Menu<Wry>,
    item: &dyn IsMenuItem<Wry>,
    position: usize,
    shown: bool,
) -> tauri::Result<()> {
    let is_shown = menu.get(item.id()).is_some();
    match (is_shown, shown) {
        (false, true) => menu.insert(item, position),
        (true, false) => menu.remove(item),
        _ => Ok(()),
    }
}

fn build_menu(app: &AppHandle) -> tauri::Result<Parts> {
    let shortcuts = settings::current(app).shortcuts;
    let item = |id, text| MenuItem::with_id(app, id, text, true, None::<&str>);
    let separator = || PredefinedMenuItem::separator(app);
    let menu = Menu::new(app)?;
    let more = Submenu::new(app, "More Captures", true)?;
    for capture in CAPTURES {
        menu.append(&capture_item(app, capture, &shortcuts)?)?;
    }
    for capture in MORE_CAPTURES {
        more.append(&capture_item(app, capture, &shortcuts)?)?;
    }
    menu.append_items(&[
        &more,
        &separator()?,
        &item("open", "Show Captures")?,
        &item(RESTORE, "Restore Last Thumbnail")?,
        &separator()?,
        &item(SETTINGS, "Settings…")?,
        &item(ABOUT, "About Flick")?,
        &item("quit", "Quit Flick")?,
    ])?;
    let pins = Submenu::with_items(
        app,
        "Pins",
        true,
        &[
            &item("unlock-pins", "Unlock All")?,
            &item("close-pins", "Close All")?,
        ],
    )?;
    Ok(Parts {
        menu,
        close_thumbnails: item("close-thumbnails", "Close All Thumbnails")?,
        pins,
    })
}

/// Shows no keys if the tool has none, or if a menu cannot show them.
fn capture_item(
    app: &AppHandle,
    (id, text, tool): Capture,
    shortcuts: &BTreeMap<Tool, Option<String>>,
) -> tauri::Result<MenuItem<Wry>> {
    let keys = shortcuts.get(&tool).cloned().flatten();
    MenuItem::with_id(app, id, text, true, keys)
}

fn on_menu_event(app: &AppHandle<Wry>, id: &str) {
    let mut captures = CAPTURES.iter().chain(&MORE_CAPTURES);
    if let Some((_, _, tool)) = captures.find(|(capture, _, _)| *capture == id) {
        selection::start(app, *tool);
        return;
    }
    match id {
        RESTORE => thumbnails::restore_last(app),
        "close-thumbnails" => thumbnails::close_all(app),
        "unlock-pins" => pins::unlock_all(app),
        "close-pins" => pins::close_all(app),
        "open" => windows::show_main(app),
        SETTINGS => windows::show_settings(app),
        ABOUT => windows::show_about(app),
        "quit" => quit::start(app, End::Quit),
        _ => {}
    }
}
