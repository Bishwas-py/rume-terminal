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
