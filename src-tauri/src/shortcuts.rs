//! The keys that work in every app.

use tauri::{plugin::TauriPlugin, AppHandle, Wry};
use tauri_plugin_global_shortcut::{Builder, GlobalShortcutExt, ShortcutState};

use crate::selection;

const CAPTURE_AREA: &str = "Control+Shift+4";

pub fn plugin() -> TauriPlugin<Wry> {
    Builder::new().build()
}

pub fn register(app: &AppHandle) -> Result<(), tauri_plugin_global_shortcut::Error> {
    app.global_shortcut()
        .on_shortcut(CAPTURE_AREA, |app, _, event| {
            if event.state == ShortcutState::Pressed {
                selection::start(app);
            }
        })
}
