//! Windows that take clicks and keys while another app stays in front.

use tauri::{
    utils::config::{BackgroundThrottlingPolicy, WindowEffectsConfig},
    window::{Effect, EffectState, EffectsBuilder},
    AppHandle, WebviewUrl,
};
use tauri_nspanel::{
    tauri_panel, CollectionBehavior, FromWindow, ManagerExt, PanelBuilder, PanelHandle, PanelLevel,
    StyleMask,
};

tauri_panel! {
    panel!(FlickPanel {
        config: {
            can_become_key_window: true,
            can_become_main_window: false,
            is_floating_panel: true
        }
    })

    panel!(QuietPanel {
        config: {
            can_become_key_window: false,
            can_become_main_window: false,
            is_floating_panel: true
        }
    })
}

/// The material of a panel with controls. Before macOS 26 there is no glass, and
/// the second effect takes its place.
pub fn glass(radius: f64) -> WindowEffectsConfig {
    EffectsBuilder::new()
        .effects([Effect::LiquidGlassRegular, Effect::Popover])
        // A panel is never the active window.
        .state(EffectState::Active)
        .radius(radius)
        .build()
}

/// Creates a hidden, transparent panel, or returns the one with this label.
/// Call it on the main thread.
pub fn get_or_create(
    app: &AppHandle,
    label: &str,
    level: PanelLevel,
) -> tauri::Result<PanelHandle<tauri::Wry>> {
    build::<FlickPanel<tauri::Wry>>(app, label, level)
}

/// A panel that takes clicks but never the keys, so typing in another app goes
/// on after a click.
pub fn get_or_create_quiet(
    app: &AppHandle,
    label: &str,
    level: PanelLevel,
) -> tauri::Result<PanelHandle<tauri::Wry>> {
    build::<QuietPanel<tauri::Wry>>(app, label, level)
}

fn build<P: FromWindow<tauri::Wry> + 'static>(
    app: &AppHandle,
    label: &str,
    level: PanelLevel,
) -> tauri::Result<PanelHandle<tauri::Wry>> {
    if let Ok(panel) = app.get_webview_panel(label) {
        return Ok(panel);
    }
    PanelBuilder::<_, P>::new(app, label)
        .url(WebviewUrl::App("index.html".into()))
        .level(level)
        .has_shadow(false)
        .hides_on_deactivate(false)
        .transparent(true)
        .style_mask(StyleMask::empty().borderless().nonactivating_panel())
        .collection_behavior(
            CollectionBehavior::new()
                .can_join_all_spaces()
                .full_screen_auxiliary()
                .stationary()
                .ignores_cycle(),
        )
        .with_window(|window| {
            window
                .decorations(false)
                .transparent(true)
                .shadow(false)
                .visible(false)
                .focused(false)
                .accept_first_mouse(true)
                .skip_taskbar(true)
                // macOS pauses a hidden page, and it would then answer the shortcut late.
                .background_throttling(BackgroundThrottlingPolicy::Disabled)
        })
        .build()
}
