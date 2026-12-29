//! The keys that work in every app.

use tauri::{plugin::TauriPlugin, AppHandle, Wry};
use tauri_plugin_global_shortcut::{Builder, GlobalShortcutExt, ShortcutState};

use crate::selection::{self, Tool};

const SHORTCUTS: [(&str, Tool); 5] = [
    ("Control+Shift+3", Tool::Fullscreen),
    ("Control+Shift+4", Tool::Area),
    ("Control+Shift+5", Tool::All),
    ("Control+Shift+6", Tool::Window),
    ("Control+Shift+7", Tool::LastArea),
];

pub fn plugin() -> TauriPlugin<Wry> {
    Builder::new().build()
}

/// Another app can hold a shortcut. The others still work then.
pub fn register(app: &AppHandle) {
    for (keys, tool) in SHORTCUTS {
        let registered = app
            .global_shortcut()
            .on_shortcut(keys, move |app, _, event| {
                if event.state == ShortcutState::Pressed {
                    selection::start(app, tool);
                }
            });
        if let Err(error) = registered {
            eprintln!("could not register {keys}: {error}");
        }
    }
}
