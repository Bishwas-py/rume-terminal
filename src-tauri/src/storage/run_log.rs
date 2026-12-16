use crate::storage::saved::saved_path;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::Mutex;
use tauri::AppHandle;

#[derive(Serialize, Deserialize, Clone)]
pub(crate) struct Past {
    pub(crate) id: String,
    pub(crate) at: u64,
    pub(crate) request: String,
    pub(crate) folder: String,
    pub(crate) cmd: String,
    pub(crate) state: String,
    pub(crate) opened: bool,
}

pub(crate) static PAST: Mutex<()> = Mutex::new(());

pub(crate) fn past_path(app: &AppHandle) -> PathBuf {
    saved_path(app).with_file_name("history.json")
}

pub(crate) fn read_past(app: &AppHandle) -> Vec<Past> {
    std::fs::read_to_string(past_path(app)).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}

pub(crate) fn change_past(app: &AppHandle, f: impl FnOnce(&mut Vec<Past>)) {
    let _held = PAST.lock().unwrap();
    let mut list = read_past(app);
    f(&mut list);
    let cut = list.len().saturating_sub(500);
    list.drain(..cut);
    let _ = std::fs::write(past_path(app), serde_json::to_string(&list).unwrap_or_default());
}

pub(crate) fn past_state(app: &AppHandle, id: &str, state: &str) {
    change_past(app, |l| l.iter_mut().filter(|p| p.id == id).for_each(|p| p.state = state.into()));
}

#[tauri::command]
pub(crate) fn history(app: AppHandle) -> Vec<Past> {
    let _held = PAST.lock().unwrap();
    read_past(&app)
}

#[tauri::command]
pub(crate) fn history_opened(app: AppHandle, id: String) {
    change_past(&app, |l| l.iter_mut().filter(|p| p.id == id).for_each(|p| p.opened = true));
}
