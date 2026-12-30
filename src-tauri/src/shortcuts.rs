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

/// `None` is off until a person chooses keys.
const DEFAULTS: [(Tool, Option<&str>); 8] = [
    (Tool::Text, None),
    (Tool::Annotate, Some("Control+Shift+Digit1")),
    (Tool::Fullscreen, Some("Control+Shift+Digit3")),
    (Tool::Area, Some("Control+Shift+Digit4")),
    (Tool::All, Some("Control+Shift+Digit5")),
    (Tool::Window, Some("Control+Shift+Digit6")),
    (Tool::LastArea, Some("Control+Shift+Digit7")),
    (Tool::Scrolling, Some("Control+Shift+Digit8")),
];

/// The key codes that macOS uses in its own shortcuts, which win over an app's.
#[rustfmt::skip]
const KEY_CODES: [(Code, i64); 81] = [
    (Code::KeyA, 0), (Code::KeyS, 1), (Code::KeyD, 2), (Code::KeyF, 3),
    (Code::KeyH, 4), (Code::KeyG, 5), (Code::KeyZ, 6), (Code::KeyX, 7),
    (Code::KeyC, 8), (Code::KeyV, 9), (Code::KeyB, 11), (Code::KeyQ, 12),
    (Code::KeyW, 13), (Code::KeyE, 14), (Code::KeyR, 15), (Code::KeyY, 16),
    (Code::KeyT, 17), (Code::Digit1, 18), (Code::Digit2, 19), (Code::Digit3, 20),
    (Code::Digit4, 21), (Code::Digit6, 22), (Code::Digit5, 23), (Code::Equal, 24),
    (Code::Digit9, 25), (Code::Digit7, 26), (Code::Minus, 27), (Code::Digit8, 28),
    (Code::Digit0, 29), (Code::BracketRight, 30), (Code::KeyO, 31), (Code::KeyU, 32),
    (Code::BracketLeft, 33), (Code::KeyI, 34), (Code::KeyP, 35), (Code::Enter, 36),
    (Code::KeyL, 37), (Code::KeyJ, 38), (Code::Quote, 39), (Code::KeyK, 40),
    (Code::Semicolon, 41), (Code::Backslash, 42), (Code::Comma, 43), (Code::Slash, 44),
    (Code::KeyN, 45), (Code::KeyM, 46), (Code::Period, 47), (Code::Tab, 48),
    (Code::Space, 49), (Code::Backquote, 50), (Code::Backspace, 51), (Code::Escape, 53),
    (Code::F17, 64), (Code::F18, 79), (Code::F19, 80), (Code::F20, 90),
    (Code::F5, 96), (Code::F6, 97), (Code::F7, 98), (Code::F3, 99),
    (Code::F8, 100), (Code::F9, 101), (Code::F11, 103), (Code::F13, 105),
    (Code::F16, 106), (Code::F14, 107), (Code::F10, 109), (Code::F12, 111),
    (Code::F15, 113), (Code::Home, 115), (Code::PageUp, 116), (Code::Delete, 117),
    (Code::F4, 118), (Code::End, 119), (Code::F2, 120), (Code::PageDown, 121),
    (Code::F1, 122), (Code::ArrowLeft, 123), (Code::ArrowRight, 124),
    (Code::ArrowDown, 125), (Code::ArrowUp, 126),
];

/// A shortcut of macOS, as Carbon describes it.
struct SystemKeys {
    code: i64,
    modifiers: i64,
    enabled: bool,
}

#[derive(Debug, thiserror::Error)]
pub enum ShortcutError {
    #[error("Add Control, Option, or Command to this key.")]
    NoModifier,
    #[error("Flick already uses these keys for something else.")]
    UsedByFlick,
    #[error("macOS uses these keys. Turn them off in System Settings > Keyboard > Keyboard Shortcuts first.")]
    UsedBySystem,
    #[error("These keys can't be a shortcut.")]
    Unknown,
}

pub fn defaults() -> BTreeMap<Tool, Option<String>> {
    DEFAULTS
        .into_iter()
        .map(|(tool, keys)| (tool, keys.map(str::to_owned)))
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

/// Drops the shortcut with these keys, if it is registered.
pub fn turn_off(app: &AppHandle, keys: &str) {
    if !app.global_shortcut().is_registered(keys) {
        return;
    }
    if let Err(error) = app.global_shortcut().unregister(keys) {
        eprintln!("could not turn off {keys}: {error}");
    }
}

/// Finds out whether these keys can work, without registering them.
pub fn check(keys: &str) -> Result<(), ShortcutError> {
    check_beside(&system_keys(), keys)
}

fn check_beside(system: &[SystemKeys], keys: &str) -> Result<(), ShortcutError> {
    let shortcut = Shortcut::from_str(keys).map_err(|_| ShortcutError::Unknown)?;
    let is_function_key = matches!(shortcut.key.to_string().as_bytes(), [b'F', b'1'..=b'9', ..]);
    let strong = Modifiers::CONTROL | Modifiers::ALT | Modifiers::SUPER;
    if !is_function_key && !shortcut.mods.intersects(strong) {
        return Err(ShortcutError::NoModifier);
    }
    if is_used(system, shortcut) {
        return Err(ShortcutError::UsedBySystem);
    }
    Ok(())
}

fn is_used(system: &[SystemKeys], shortcut: Shortcut) -> bool {
    /// The bits of the modifiers in Carbon.
    const MODIFIERS: [(Modifiers, i64); 4] = [
        (Modifiers::SUPER, 0x0100),
        (Modifiers::SHIFT, 0x0200),
        (Modifiers::ALT, 0x0800),
        (Modifiers::CONTROL, 0x1000),
    ];
    const FN: i64 = 0x2_0000;
    /// From here on, all codes are function and arrow keys. Carbon always reports
    /// the Fn key for them.
    const FIRST_FN_CODE: i64 = 64;

    let Some((_, code)) = KEY_CODES.iter().find(|(key, _)| *key == shortcut.key) else {
        return false;
    };
    let mut wanted = 0;
    for (modifier, bit) in MODIFIERS {
        if shortcut.mods.contains(modifier) {
            wanted |= bit;
        }
    }
    system.iter().any(|keys| {
        let ignored = if *code >= FIRST_FN_CODE { FN } else { 0 };
        keys.enabled && keys.code == *code && keys.modifiers & !ignored == wanted
    })
}

/// Every shortcut in System Settings.
fn system_keys() -> Vec<SystemKeys> {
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
            Some(SystemKeys {
                code: key
                    .objectForKey(ns_string!("kHISymbolicHotKeyCode"))?
                    .as_i64(),
                modifiers: key
                    .objectForKey(ns_string!("kHISymbolicHotKeyModifiers"))?
                    .as_i64(),
                enabled: key
                    .objectForKey(ns_string!("kHISymbolicHotKeyEnabled"))?
                    .as_bool(),
            })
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
            assert!(check_beside(&[], keys).is_ok(), "{keys}");
        }
        for keys in ["KeyA", "Shift+Digit4", "Shift+KeyF"] {
            assert!(
                matches!(check_beside(&[], keys), Err(ShortcutError::NoModifier)),
                "{keys}"
            );
        }
        assert!(matches!(
            check_beside(&[], "Control+Nothing"),
            Err(ShortcutError::Unknown)
        ));
    }

    #[test]
    fn keys_of_macos_are_refused_while_they_are_on() {
        let keys = |code, modifiers, enabled| SystemKeys {
            code,
            modifiers,
            enabled,
        };
        let system = [
            keys(49, 0x0100, true),    // Command+Space
            keys(21, 0x1300, true),    // Control+Shift+Command+4
            keys(123, 0x2_1000, true), // Control+Left, always with Fn
            keys(3, 0x2_1000, true),   // Fn+Control+F
            keys(20, 0x0300, false),   // Shift+Command+3, turned off
        ];
        let cases = [
            ("Super+Space", true),
            ("Control+Shift+Super+Digit4", true),
            ("Control+ArrowLeft", true),
            ("Control+KeyF", false),
            ("Shift+Super+Digit3", false),
            ("Control+Shift+Digit4", false),
        ];
        for (keys, used) in cases {
            let refused = matches!(
                check_beside(&system, keys),
                Err(ShortcutError::UsedBySystem)
            );
            assert_eq!(refused, used, "{keys}");
        }
    }

    #[test]
    fn every_default_can_be_registered() {
        for keys in DEFAULTS.into_iter().filter_map(|(_, keys)| keys) {
            assert!(check_beside(&[], keys).is_ok(), "{keys}");
        }
    }
}
