//! Screen Recording access, which macOS requires for every capture.

use objc2_app_kit::NSWorkspace;
use objc2_foundation::{ns_string, NSString, NSURL};
use tauri::AppHandle;

use crate::{
    quit::{self, End},
    screen,
};

#[tauri::command]
pub fn has_screen_permission() -> bool {
    screen::has_permission()
}

/// macOS asks only once, so this also opens the page of System Settings.
#[tauri::command]
pub fn request_screen_permission() {
    if screen::request_permission() {
        return;
    }
    open_settings(ns_string!(
        "x-apple.systempreferences:com.apple.preference.security?Privacy_ScreenCapture"
    ));
}

/// Opens a page of System Settings.
pub fn open_settings(page: &NSString) {
    if let Some(url) = NSURL::URLWithString(page) {
        NSWorkspace::sharedWorkspace().openURL(&url);
    }
}

/// macOS gives a new permission to an app only when it starts.
#[tauri::command]
pub fn restart(app: AppHandle) {
    quit::start(&app, End::Restart);
}
