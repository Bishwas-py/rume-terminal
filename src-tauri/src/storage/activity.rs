use crate::clock::now;
use crate::state::App;
use crate::storage::saved::saved_path;
use serde::{Deserialize, Serialize};
use std::io::Write;
use std::path::PathBuf;
use tauri::AppHandle;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Event {
    pub at: u64,
    pub folder: String,
    pub cmd: Option<String>,
}

pub fn relink_lines(text: &str, old: &str, new: &str) -> String {
    text.lines().map(|l| match serde_json::from_str::<serde_json::Value>(l) {
        Ok(mut v) if v["folder"] == old => {
            v["folder"] = new.into();
            v.to_string()
        }
        _ => l.to_string(),
    }).map(|l| l + "\n").collect()
}

pub(crate) fn activity_path(app: &AppHandle) -> PathBuf {
    saved_path(app).with_file_name("activity.jsonl")
}

pub(crate) fn record(app: &AppHandle, st: &App, folder: &str, cmd: Option<String>) {
    let e = Event { at: now(), folder: folder.into(), cmd };
    if let (Ok(line), Ok(mut f)) = (serde_json::to_string(&e), std::fs::OpenOptions::new().create(true).append(true).open(activity_path(app))) {
        let _ = writeln!(f, "{line}");
    }
    st.events.lock().unwrap().push(e);
}

#[cfg(test)]
mod tests {
    use super::*;


    #[test]
    fn history_follows_a_moved_folder() {
        let text = "{\"folder\":\"/u/Desktop/orbit\",\"cmd\":\"ls\"}\n{\"folder\":\"/u/Desktop/orbit-2\",\"cmd\":\"pwd\"}\nnot json\n";
        let out = relink_lines(text, "/u/Desktop/orbit", "/u/Projects/orbit");
        assert_eq!(out, "{\"cmd\":\"ls\",\"folder\":\"/u/Projects/orbit\"}\n{\"folder\":\"/u/Desktop/orbit-2\",\"cmd\":\"pwd\"}\nnot json\n");
    }

}
