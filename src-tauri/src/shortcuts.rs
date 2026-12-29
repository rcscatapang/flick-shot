//! The keys that work in every app.

use std::{collections::BTreeMap, str::FromStr};

use objc2_core_foundation::{CFArray, CFRetained};
use objc2_foundation::{ns_string, NSArray, NSDictionary, NSNumber, NSString};
use tauri::{plugin::TauriPlugin, AppHandle, Wry};
use tauri_plugin_global_shortcut::{
    Builder, Code, GlobalShortcutExt, Modifiers, Shortcut, ShortcutState,
};

use crate::{
    selection::{self, Tool},
    settings,
};

const DEFAULTS: [(Tool, &str); 7] = [
    (Tool::Text, "Control+Shift+Digit2"),
    (Tool::Fullscreen, "Control+Shift+Digit3"),
    (Tool::Area, "Control+Shift+Digit4"),
    (Tool::All, "Control+Shift+Digit5"),
    (Tool::Window, "Control+Shift+Digit6"),
    (Tool::LastArea, "Control+Shift+Digit7"),
    (Tool::Scrolling, "Control+Shift+Digit8"),
];

/// The screenshot keys of macOS, by their key code. They win over an app's.
const SYSTEM_KEYS: [(Code, i64); 4] = [
    (Code::Digit3, 20),
    (Code::Digit4, 21),
    (Code::Digit5, 23),
    (Code::Digit6, 22),
];

#[derive(Debug, thiserror::Error)]
pub enum ShortcutError {
    #[error("Add Control, Option, or Command to this key.")]
    NoModifier,
    #[error("Flick already uses these keys for something else.")]
    UsedByFlick,
    #[error("macOS uses these keys. Turn them off in System Settings > Keyboard > Keyboard Shortcuts > Screenshots first.")]
    UsedBySystem,
    #[error("These keys can't be a shortcut.")]
    Unknown,
}

pub fn defaults() -> BTreeMap<Tool, Option<String>> {
    DEFAULTS
        .into_iter()
        .map(|(tool, keys)| (tool, Some(keys.to_owned())))
        .collect()
}

pub fn plugin() -> TauriPlugin<Wry> {
    Builder::new().build()
}

/// Registers the shortcuts from the settings and drops all others. Another app
/// can hold one of them. The rest still work then.
pub fn register(app: &AppHandle) {
    unregister(app);
    for (tool, keys) in settings::current(app).shortcuts {
        let Some(keys) = keys else {
            continue;
        };
        let registered = app
            .global_shortcut()
            .on_shortcut(keys.as_str(), move |app, _, event| {
                if event.state == ShortcutState::Pressed {
                    selection::start(app, tool);
                }
            });
        if let Err(error) = registered {
            eprintln!("could not register {keys}: {error}");
        }
    }
}

pub fn unregister(app: &AppHandle) {
    if let Err(error) = app.global_shortcut().unregister_all() {
        eprintln!("could not turn off the shortcuts: {error}");
    }
}

/// Finds out whether these keys can work, without registering them.
pub fn check(keys: &str) -> Result<(), ShortcutError> {
    let shortcut = Shortcut::from_str(keys).map_err(|_| ShortcutError::Unknown)?;
    let is_function_key = matches!(shortcut.key.to_string().as_bytes(), [b'F', b'1'..=b'9', ..]);
    let strong = Modifiers::CONTROL | Modifiers::ALT | Modifiers::SUPER;
    if !is_function_key && !shortcut.mods.intersects(strong) {
        return Err(ShortcutError::NoModifier);
    }
    if is_used_by_system(shortcut) {
        return Err(ShortcutError::UsedBySystem);
    }
    Ok(())
}

fn is_used_by_system(shortcut: Shortcut) -> bool {
    /// Command and Shift, as Carbon counts them.
    const COMMAND_SHIFT: i64 = 0x0100 | 0x0200;

    if shortcut.mods != Modifiers::SUPER | Modifiers::SHIFT {
        return false;
    }
    let Some((_, code)) = SYSTEM_KEYS.iter().find(|(key, _)| *key == shortcut.key) else {
        return false;
    };
    system_keys()
        .iter()
        .any(|(used, modifiers, enabled)| used == code && *modifiers == COMMAND_SHIFT && *enabled)
}

/// The key code, modifiers, and state of every shortcut in System Settings.
fn system_keys() -> Vec<(i64, i64, bool)> {
    #[link(name = "Carbon", kind = "framework")]
    unsafe extern "C" {
        fn CopySymbolicHotKeys(keys: *mut *const CFArray) -> i32;
    }

    let mut keys = std::ptr::null();
    // SAFETY: Carbon writes a pointer that the caller must release.
    let keys = unsafe {
        if CopySymbolicHotKeys(&mut keys) != 0 {
            return Vec::new();
        }
        let Some(keys) = std::ptr::NonNull::new(keys.cast_mut()) else {
            return Vec::new();
        };
        CFRetained::from_raw(keys)
    };
    // SAFETY: Carbon documents an array of dictionaries with string keys and
    // number values.
    let keys: &NSArray<NSDictionary<NSString, NSNumber>> = unsafe { &*(&raw const *keys).cast() };
    keys.iter()
        .filter_map(|key| {
            Some((
                key.objectForKey(ns_string!("kHISymbolicHotKeyCode"))?
                    .as_i64(),
                key.objectForKey(ns_string!("kHISymbolicHotKeyModifiers"))?
                    .as_i64(),
                key.objectForKey(ns_string!("kHISymbolicHotKeyEnabled"))?
                    .as_bool(),
            ))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shortcut_needs_a_key_that_typing_does_not_use() {
        for keys in [
            "Control+Shift+Digit4",
            "Alt+KeyA",
            "Super+KeyJ",
            "F6",
            "Shift+F12",
        ] {
            assert!(check(keys).is_ok(), "{keys}");
        }
        for keys in ["KeyA", "Shift+Digit4", "Shift+KeyF"] {
            assert!(
                matches!(check(keys), Err(ShortcutError::NoModifier)),
                "{keys}"
            );
        }
        assert!(matches!(
            check("Control+Nothing"),
            Err(ShortcutError::Unknown)
        ));
    }

    #[test]
    fn every_default_can_be_registered() {
        for (_, keys) in DEFAULTS {
            assert!(check(keys).is_ok(), "{keys}");
        }
    }
}
