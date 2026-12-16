use crate::clock::now;
use crate::os::{self, Slash};
use crate::paths::home;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;
use tauri::{AppHandle, Manager};

#[derive(Serialize, Deserialize, Clone)]
pub(crate) struct Entry {
    pub(crate) text: String,
    pub(crate) folder: String,
    pub(crate) at: u64,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub(crate) image: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) images: Vec<String>,
}

#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
pub(crate) struct AppData {
    pub(crate) notes: Vec<String>,
    pub(crate) log: Vec<Entry>,
    pub(crate) folders: Vec<String>,
    pub(crate) roots: Vec<String>,
    pub(crate) not_roots: Vec<String>,
    pub(crate) theme: String,
    pub(crate) indexed: bool,
    pub(crate) settings: Settings,
    pub(crate) hidden: Vec<String>,
    pub(crate) seeded: bool,
    pub(crate) ids: HashMap<String, String>,
    pub(crate) lost: Vec<String>,
}

pub(crate) fn saved_path(app: &AppHandle) -> PathBuf {
    let dir = app.path().app_data_dir().unwrap_or_else(|_| home().join(".rume"));
    let _ = std::fs::create_dir_all(&dir);
    dir.join("saved.json")
}

pub(crate) fn data_file(app: &AppHandle, name: &str) -> PathBuf {
    saved_path(app).with_file_name(name)
}

pub(crate) fn change_saved(app: &AppHandle, f: impl FnOnce(&mut AppData)) -> Result<(), String> {
    let mut s = read_saved(app);
    f(&mut s);
    write_saved(app, &s)
}

pub(crate) fn read_saved(app: &AppHandle) -> AppData {
    parse_saved_on(os::WINDOWS, &std::fs::read_to_string(saved_path(app)).unwrap_or_default())
}

pub(crate) fn parse_saved_on(win: bool, json: &str) -> AppData {
    let mut s: AppData = serde_json::from_str(json).unwrap_or_default();
    for p in s.folders.iter_mut().chain(s.roots.iter_mut()).chain(s.hidden.iter_mut()) {
        *p = os::slash_on(win, p);
    }
    s
}

pub(crate) fn write_saved(app: &AppHandle, s: &AppData) -> Result<(), String> {
    std::fs::write(saved_path(app), serde_json::to_string_pretty(s).map_err(|e| e.to_string())?).map_err(|e| e.to_string())
}

#[tauri::command]
pub(crate) fn save_image(app: AppHandle, bytes: Vec<u8>, ext: String) -> Result<String, String> {
    let ext: String = ext.chars().filter(|c| c.is_ascii_alphanumeric()).take(5).collect();
    let dir = data_file(&app, "images");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let path = dir.join(format!("{}.{}", now(), if ext.is_empty() { "png" } else { &ext }));
    std::fs::write(&path, bytes).map_err(|e| e.to_string())?;
    Ok(path.slash())
}

#[tauri::command]
pub(crate) fn save_log(app: AppHandle, log: Vec<Entry>) -> Result<(), String> {
    change_saved(&app, |s| s.log = log)
}

#[derive(Serialize, Deserialize, Clone)]
pub(crate) struct ScreenSizes {
    pub(crate) font_size: u8,
    pub(crate) panel_size: u8,
}

#[derive(Serialize, Deserialize, Clone)]
#[serde(default)]
pub(crate) struct Settings {
    pub(crate) see_through: u8,
    pub(crate) font_size: u8,
    pub(crate) panel_size: u8,
    pub(crate) fit_screen: bool,
    pub(crate) screen_sizes: std::collections::HashMap<String, ScreenSizes>,
    pub(crate) font: String,
    pub(crate) suggest_on_open: bool,
    pub(crate) prompt_row: bool,
    pub(crate) combined_tabs: bool,
    pub(crate) ai: bool,
    pub(crate) bg: String,
}

impl Default for Settings {
    fn default() -> Self {
        Settings { see_through: 5, font_size: 0, panel_size: 0, fit_screen: false, screen_sizes: Default::default(), font: String::new(), suggest_on_open: true, prompt_row: true, combined_tabs: false, ai: true, bg: String::new() }
    }
}

#[tauri::command]
pub(crate) fn set_settings(app: AppHandle, settings: Settings) -> Result<(), String> {
    change_saved(&app, |s| s.settings = settings)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folders_saved_as_verbatim_windows_paths_load_forward_slashed() {
        let s = parse_saved_on(true, r#"{"folders":["\\\\?\\C:\\Users\\me"],"roots":["C:\\code"],"hidden":["\\\\?\\c:\\old"]}"#);
        assert_eq!(s.folders, ["C:/Users/me"]);
        assert_eq!(s.roots, ["C:/code"]);
        assert_eq!(s.hidden, ["C:/old"]);
        assert_eq!(parse_saved_on(false, r#"{"folders":["/p/alpha"]}"#).folders, ["/p/alpha"]);
    }

    #[test]
    fn settings_missing_from_an_older_file_take_their_defaults() {
        let s = parse_saved_on(false, r#"{"theme":"night","settings":{"font_size":14,"ai":false}}"#);
        assert_eq!(s.theme, "night");
        assert_eq!((s.settings.font_size, s.settings.ai), (14, false));
        assert_eq!((s.settings.see_through, s.settings.suggest_on_open, s.settings.prompt_row, s.settings.combined_tabs), (5, true, true, false));
        let empty = parse_saved_on(false, "not json");
        assert_eq!((empty.settings.see_through, empty.folders.len()), (5, 0));
    }

    #[test]
    fn app_data_comes_back_the_same_after_writing_it_pretty() {
        let mut s = parse_saved_on(false, r#"{"folders":["/p/a"],"theme":"paper","ids":{"/p/a":"package.json:a"},"lost":["/p/old"]}"#);
        s.settings.bg = "#102030".into();
        let text = serde_json::to_string_pretty(&s).unwrap();
        assert!(text.contains("\n  \"folders\""), "saved.json stays pretty");
        let back = parse_saved_on(false, &text);
        assert_eq!(serde_json::to_value(&back).unwrap(), serde_json::to_value(&s).unwrap());
    }

    #[test]
    fn notes_keep_every_image_through_save_and_load() {
        let sent = serde_json::json!({ "text": "[image 1] hey [image 2]", "folder": "/p/a", "at": 1, "images": ["/i/1.png", "/i/2.png"] });
        let entry: Entry = serde_json::from_value(sent.clone()).unwrap();
        let back = serde_json::to_value(&entry).unwrap();
        assert_eq!(back["images"], sent["images"]);
        assert_eq!(back["text"], sent["text"]);
    }

}
