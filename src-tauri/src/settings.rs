//! What a person can change about Flick.

use std::{
    collections::BTreeMap,
    fs,
    path::PathBuf,
    sync::{PoisonError, RwLock},
};

use serde::{
    de::{value, IntoDeserializer},
    Deserialize, Deserializer, Serialize,
};
use serde_json::{Map, Value};
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_autostart::ManagerExt;

use crate::{
    history,
    library::Mode,
    selection::Tool,
    shortcuts::{self, ShortcutError},
    store::{Store, StoreError},
    tray,
};

const NAME: &str = "settings";
const CHANGED_EVENT: &str = "settings-changed";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    pub play_sound: bool,
    pub copy_after_capture: bool,
    pub save_after_capture: bool,
    pub folder: PathBuf,
    pub format: FileFormat,
    /// From 1 to 100, for JPEG.
    pub quality: u8,
    pub scale_to_1x: bool,
    pub convert_to_srgb: bool,
    pub window_shadow: bool,
    /// Whether the crosshair and the magnifier show without Command.
    pub show_guides: bool,
    /// Whether copied text is one line.
    pub join_lines: bool,
    pub show_thumbnail: bool,
    pub thumbnail_corner: Corner,
    pub thumbnail_size: ThumbnailSize,
    /// How long a thumbnail stays. `None` keeps it until it is closed.
    pub thumbnail_seconds: Option<u32>,
    pub keep_history: bool,
    /// `None` keeps captures until they are deleted by hand.
    pub history_days: Option<u32>,
    pub presets: Vec<Preset>,
    /// Which captures go on a background by themselves.
    pub auto_background: AutoBackground,
    /// The name of the preset for them. `None` only if there are no presets.
    pub auto_preset: Option<String>,
    /// Keys such as `Control+Shift+Digit4`. `None` turns a shortcut off.
    #[serde(deserialize_with = "known_tools")]
    pub shortcuts: BTreeMap<Tool, Option<String>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum FileFormat {
    Png,
    Jpeg,
}

/// Only the page knows what a background holds.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Preset {
    pub name: String,
    pub background: Value,
}

/// Leaves out the tools that only a newer Flick has.
fn known_tools<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<BTreeMap<Tool, Option<String>>, D::Error> {
    let mut known = BTreeMap::new();
    for (name, keys) in BTreeMap::<String, Option<String>>::deserialize(deserializer)? {
        let name: value::StringDeserializer<value::Error> = name.into_deserializer();
        if let Ok(tool) = Tool::deserialize(name) {
            known.insert(tool, keys);
        }
    }
    Ok(known)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AutoBackground {
    Never,
    Windows,
    All,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Corner {
    BottomLeft,
    BottomRight,
    TopLeft,
    TopRight,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ThumbnailSize {
    Small,
    Medium,
    Large,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            play_sound: true,
            copy_after_capture: true,
            save_after_capture: false,
            folder: PathBuf::new(),
            format: FileFormat::Png,
            quality: 90,
            scale_to_1x: false,
            convert_to_srgb: false,
            window_shadow: true,
            show_guides: false,
            join_lines: false,
            show_thumbnail: true,
            thumbnail_corner: Corner::BottomLeft,
            thumbnail_size: ThumbnailSize::Medium,
            thumbnail_seconds: Some(30),
            keep_history: true,
            history_days: Some(30),
            presets: Vec::new(),
            auto_background: AutoBackground::Never,
            auto_preset: None,
            shortcuts: shortcuts::defaults(),
        }
    }
}

impl Settings {
    /// One value that this version cannot read does not take the others with it.
    fn from_saved(saved: Value) -> Settings {
        let Value::Object(saved) = saved else {
            return Settings::default();
        };
        let mut readable = Map::new();
        for (name, value) in saved {
            let alone = Value::Object(Map::from_iter([(name.clone(), value.clone())]));
            match Settings::deserialize(alone) {
                Ok(_) => {
                    readable.insert(name, value);
                }
                Err(error) => {
                    eprintln!("ignored the setting {name}: {error}");
                    if name == "historyDays" {
                        // The default would delete captures that a person kept.
                        readable.insert(name, Value::Null);
                    }
                }
            }
        }
        Settings::deserialize(Value::Object(readable)).unwrap_or_default()
    }

    /// Makes sure that the preset for new captures is one that exists.
    fn with_a_known_preset(mut self) -> Settings {
        let exists = |name: &String| self.presets.iter().any(|preset| preset.name == *name);
        if !self.auto_preset.as_ref().is_some_and(exists) {
            self.auto_preset = self.presets.first().map(|preset| preset.name.clone());
        }
        self
    }

    /// A tool that is newer than the saved settings gets its default, unless a
    /// person already uses those keys for something else.
    fn with_every_tool(mut self) -> Settings {
        for (tool, keys) in shortcuts::defaults() {
            if self.shortcuts.contains_key(&tool) {
                continue;
            }
            let is_taken = self
                .shortcuts
                .values()
                .flatten()
                .any(|used| Some(used) == keys.as_ref());
            self.shortcuts.insert(tool, keys.filter(|_| !is_taken));
        }
        self
    }

    /// The preset that a new capture gets by itself.
    pub fn preset_for(&self, mode: Mode) -> Option<&Preset> {
        let applies = match self.auto_background {
            AutoBackground::Never => false,
            AutoBackground::Windows => mode == Mode::Window,
            AutoBackground::All => true,
        };
        let name = self.auto_preset.as_ref().filter(|_| applies)?;
        self.presets.iter().find(|preset| preset.name == *name)
    }
}

/// The settings in memory. Changes are saved before they apply.
pub struct SettingsState(RwLock<Settings>);

/// Falls back to the defaults if the saved settings cannot be read.
pub fn load(app: &AppHandle) -> Result<(), Box<dyn std::error::Error>> {
    let saved: Option<Value> = app.state::<Store>().recall(NAME)?;
    let mut settings = saved
        .map_or_else(Settings::default, Settings::from_saved)
        .with_a_known_preset()
        .with_every_tool();
    if settings.folder.as_os_str().is_empty() {
        settings.folder = own_folder(app)?;
    }
    app.manage(SettingsState(RwLock::new(settings)));
    Ok(())
}

fn own_folder(app: &AppHandle) -> tauri::Result<PathBuf> {
    Ok(app.path().picture_dir()?.join("Flick"))
}

/// Where captures are saved. Flick creates its own folder when it is needed.
/// Another folder that is missing can be on a disk that is not connected, so it
/// stays missing and saving fails.
pub fn save_folder(app: &AppHandle) -> PathBuf {
    let folder = current(app).folder;
    if own_folder(app).is_ok_and(|own| own == folder) {
        if let Err(error) = fs::create_dir_all(&folder) {
            eprintln!("could not create {}: {error}", folder.display());
        }
    }
    folder
}

pub fn current(app: &AppHandle) -> Settings {
    let state = app.state::<SettingsState>();
    let settings = state.0.read().unwrap_or_else(PoisonError::into_inner);
    settings.clone()
}

fn save(app: &AppHandle, settings: Settings) -> Result<(), StoreError> {
    app.state::<Store>().remember(NAME, &settings)?;
    let state = app.state::<SettingsState>();
    *state.0.write().unwrap_or_else(PoisonError::into_inner) = settings.clone();
    if let Err(error) = app.emit(CHANGED_EVENT, settings) {
        eprintln!("could not tell the windows about the settings: {error}");
    }
    Ok(())
}

#[tauri::command]
pub fn get_settings(app: AppHandle) -> Settings {
    current(&app)
}

/// Saves everything except the shortcuts, which `set_shortcut` checks first.
#[tauri::command(async)]
pub fn update_settings(app: AppHandle, settings: Settings) -> Result<(), String> {
    let settings = Settings {
        quality: settings.quality.clamp(1, 100),
        shortcuts: current(&app).shortcuts,
        ..settings
    }
    .with_a_known_preset();
    save(&app, settings).map_err(|e| e.to_string())?;
    history::delete_old(&app);
    Ok(())
}

/// Keeps the old keys if macOS refuses the new ones.
#[tauri::command]
pub fn set_shortcut(app: AppHandle, tool: Tool, keys: Option<String>) -> Result<(), String> {
    let mut settings = current(&app);
    if let Some(keys) = &keys {
        let taken = settings
            .shortcuts
            .iter()
            .any(|(other, used)| *other != tool && used.as_ref() == Some(keys));
        if taken {
            return Err(ShortcutError::UsedByFlick.to_string());
        }
        shortcuts::check(keys).map_err(|e| e.to_string())?;
    }
    let is_off = keys.is_none();
    let before = settings.shortcuts.insert(tool, keys).flatten();
    save(&app, settings).map_err(|e| e.to_string())?;
    tray::show_shortcuts(&app);
    // New keys start to work when the page ends its pause.
    if let (true, Some(before)) = (is_off, before) {
        shortcuts::turn_off(&app, &before);
    }
    Ok(())
}

/// Lets a person press keys that are already a shortcut while they choose new
/// ones.
#[tauri::command]
pub fn pause_shortcuts(app: AppHandle, paused: bool) {
    if paused {
        shortcuts::unregister(&app);
    } else {
        shortcuts::register(&app);
    }
}

/// The system keeps the login item, so its state is always read from there.
#[tauri::command]
pub fn get_launch_at_login(app: AppHandle) -> Result<bool, String> {
    app.autolaunch().is_enabled().map_err(|e| e.to_string())
}

#[tauri::command]
pub fn set_launch_at_login(app: AppHandle, enabled: bool) -> Result<bool, String> {
    if enabled != get_launch_at_login(app.clone())? {
        let autolaunch = app.autolaunch();
        let result = if enabled {
            autolaunch.enable()
        } else {
            autolaunch.disable()
        };
        result.map_err(|e| e.to_string())?;
    }
    get_launch_at_login(app)
}

/// The login item holds the path of the copy that created it. This points it at
/// this copy, for an app that was moved or installed again. A dev build leaves
/// it alone.
pub fn update_login_item(app: &AppHandle) -> Result<(), Box<dyn std::error::Error>> {
    let autolaunch = app.autolaunch();
    if tauri::is_dev() || !autolaunch.is_enabled()? {
        return Ok(());
    }
    let file = format!("Library/LaunchAgents/{}.plist", app.package_info().name);
    let login_item = std::fs::read_to_string(app.path().home_dir()?.join(file))?;
    let this_copy = std::env::current_exe()?.canonicalize()?;
    if !login_item.contains(&format!("<string>{}</string>", this_copy.display())) {
        autolaunch.enable()?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_preset_applies_only_to_the_chosen_captures() {
        let preset = Preset {
            name: "Blog".to_owned(),
            background: Value::Null,
        };
        let mut settings = Settings {
            presets: vec![preset],
            auto_background: AutoBackground::Windows,
            auto_preset: Some("Blog".to_owned()),
            ..Settings::default()
        };
        assert!(settings.preset_for(Mode::Window).is_some());
        assert!(settings.preset_for(Mode::Area).is_none());
        // Settings shows the first preset when the chosen one is gone, or when
        // none was chosen, so that one has to apply.
        for gone in [Some("Deleted".to_owned()), None] {
            settings.auto_preset = gone;
            settings = settings.with_a_known_preset();
            assert_eq!(settings.preset_for(Mode::Window).unwrap().name, "Blog");
        }
        settings.presets.clear();
        assert_eq!(settings.with_a_known_preset().auto_preset, None);
    }

    #[test]
    fn a_value_from_a_newer_version_does_not_reset_the_others() {
        let saved = serde_json::json!({
            "historyDays": null,
            "copyAfterCapture": false,
            "format": "webp",
            "shortcuts": { "area": null, "record": "Alt+KeyR", "text": "Alt+KeyT" },
        });
        let settings = Settings::from_saved(saved);
        assert_eq!(settings.history_days, None);
        assert!(!settings.copy_after_capture);
        assert_eq!(settings.format, FileFormat::Png);
        assert_eq!(
            settings.shortcuts,
            BTreeMap::from([
                (Tool::Area, None),
                (Tool::Text, Some("Alt+KeyT".to_owned()))
            ])
        );
        // Deleting too little is better than deleting too much.
        let unclear = Settings::from_saved(serde_json::json!({ "historyDays": "forever" }));
        assert_eq!(unclear.history_days, None);
    }

    #[test]
    fn a_new_tool_does_not_take_keys_that_are_in_use() {
        fn load(shortcuts: Value) -> BTreeMap<Tool, Option<String>> {
            Settings::from_saved(serde_json::json!({ "shortcuts": shortcuts }))
                .with_every_tool()
                .shortcuts
        }
        let annotate = "Control+Shift+Digit1";
        let taken = load(serde_json::json!({ "window": annotate }));
        assert_eq!(taken[&Tool::Annotate], None);
        assert_eq!(taken[&Tool::Window].as_deref(), Some(annotate));
        // Text had these keys by default once. They keep working for a person
        // who has them.
        let old = load(serde_json::json!({ "text": "Control+Shift+Digit2" }));
        assert_eq!(old[&Tool::Text].as_deref(), Some("Control+Shift+Digit2"));
        assert_eq!(old[&Tool::Annotate].as_deref(), Some(annotate));
    }

    #[test]
    fn settings_from_an_older_version_get_the_new_defaults() {
        let settings: Settings =
            serde_json::from_str(r#"{"format":"jpeg","shortcuts":{"area":null},"removed":1}"#)
                .unwrap();
        assert_eq!(settings.format, FileFormat::Jpeg);
        assert_eq!(settings.shortcuts.get(&Tool::Area), Some(&None));
        assert!(settings.copy_after_capture);
    }
}
