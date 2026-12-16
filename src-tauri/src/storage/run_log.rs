use crate::storage::app_files::{read_json, write_json};
use crate::storage::saved::data_file;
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
    data_file(app, "history.json")
}

pub(crate) fn read_past(app: &AppHandle) -> Vec<Past> {
    read_json(&past_path(app))
}

pub(crate) fn change_past(app: &AppHandle, f: impl FnOnce(&mut Vec<Past>)) {
    let _held = PAST.lock().unwrap();
    let mut list = read_past(app);
    f(&mut list);
    let cut = list.len().saturating_sub(500);
    list.drain(..cut);
    write_json(&past_path(app), &list);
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
