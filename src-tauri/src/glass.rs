//! Lets pages draw the glass of macOS 26 with `-apple-visual-effect`.
//!
//! WebKit offers it only to pages that look like the system. Without that, the
//! `glass` style in `index.css` falls back to a plain background.

use objc2::{
    msg_send,
    rc::Retained,
    runtime::{AnyClass, AnyObject},
    sel,
};
use tauri::{
    plugin::{Builder, TauriPlugin},
    Webview, Wry,
};

pub fn plugin() -> TauriPlugin<Wry> {
    Builder::new("glass").on_webview_ready(turn_on).build()
}

fn turn_on(webview: Webview<Wry>) {
    // SAFETY: Tauri passes the page's WKWebView, on the main thread.
    let allowed = webview.with_webview(|page| unsafe { allow(&*page.inner().cast::<AnyObject>()) });
    if let Err(error) = allowed {
        eprintln!("could not turn on glass: {error}");
    }
}

/// # Safety
///
/// `page` must be a WKWebView, and this must run on the main thread.
unsafe fn allow(page: &AnyObject) {
    if AnyClass::get(c"NSGlassEffectView").is_none() {
        return;
    }
    // SAFETY: every WKWebView has a configuration with preferences. The setter is
    // not public, so another macOS may not have it.
    unsafe {
        let configuration: Retained<AnyObject> = msg_send![page, configuration];
        let preferences: Retained<AnyObject> = msg_send![&configuration, preferences];
        let known: bool =
            msg_send![&preferences, respondsToSelector: sel!(_setUseSystemAppearance:)];
        if known {
            let () = msg_send![&preferences, _setUseSystemAppearance: true];
        }
    }
}
