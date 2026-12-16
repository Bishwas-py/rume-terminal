use crate::agents::sessions::{Kept, Prompt};
use crate::storage::activity::Event;
use crate::terminal::pty;
use crate::terminal::runs::Run;
use portable_pty::MasterPty;
use std::collections::HashMap;
use std::io::Write;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

pub(crate) struct Session {
    pub(crate) writer: Box<dyn Write + Send>,
    pub(crate) master: Box<dyn MasterPty + Send>,
    pub(crate) child: Box<dyn portable_pty::Child + Send + Sync>,
    pub(crate) line: String,
    pub(crate) folder: String,
    pub(crate) backlog: Arc<pty::Backlog>,
}

pub(crate) fn tab_folder(st: &App, id: &str) -> String {
    st.sessions.lock().unwrap().get(id).map_or_else(|| id.split('\u{1}').next().unwrap_or(id).to_string(), |s| s.folder.clone())
}

#[derive(Default)]
pub(crate) struct App {
    pub(crate) sessions: Mutex<HashMap<String, Session>>,
    pub(crate) last_cmd: Arc<Mutex<HashMap<String, String>>>,
    pub(crate) watchers: Mutex<HashMap<String, notify::RecommendedWatcher>>,
    pub(crate) prompts: Mutex<Vec<Prompt>>,
    pub(crate) events: Mutex<Vec<Event>>,
    pub(crate) runs: Mutex<HashMap<String, Run>>,
    pub(crate) ready: Mutex<Option<Option<String>>>,
    pub(crate) titles: Mutex<HashMap<PathBuf, (std::time::SystemTime, Kept)>>,
    pub(crate) history_at: Mutex<Vec<Option<std::time::SystemTime>>>,
}

pub(crate) fn watch_once(st: &App, key: &str, path: &std::path::Path, mode: notify::RecursiveMode, mut on_change: impl FnMut(notify::Event) + Send + 'static) -> Result<(), String> {
    use notify::Watcher;
    let mut ws = st.watchers.lock().unwrap();
    if ws.contains_key(key) {
        return Ok(());
    }
    let mut w = notify::recommended_watcher(move |res: notify::Result<notify::Event>| {
        if let Ok(ev) = res {
            on_change(ev);
        }
    })
    .map_err(|e| e.to_string())?;
    w.watch(path, mode).map_err(|e| e.to_string())?;
    ws.insert(key.to_string(), w);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_is_watched_once_per_key_and_reports_changes() {
        let dir = tempfile::tempdir().unwrap();
        let st = App::default();
        let (tx, rx) = std::sync::mpsc::channel();
        watch_once(&st, "k", dir.path(), notify::RecursiveMode::NonRecursive, move |ev| { let _ = tx.send(ev.paths); }).unwrap();
        watch_once(&st, "k", dir.path(), notify::RecursiveMode::NonRecursive, |_| panic!("watched twice")).unwrap();
        assert_eq!(st.watchers.lock().unwrap().len(), 1);
        std::fs::write(dir.path().join("a.css"), "x").unwrap();
        let seen = |paths: Vec<PathBuf>| paths.iter().any(|p| p.ends_with("a.css"));
        let events = std::iter::from_fn(|| rx.recv_timeout(std::time::Duration::from_secs(5)).ok());
        assert!(events.take(20).any(seen), "the new file was never reported");
    }
}
