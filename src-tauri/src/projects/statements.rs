use crate::agents::asking::ask_harness;
use crate::agents::registry;
use crate::clock::{ago, now};
use crate::git::{git, git_brief};
use crate::os;
use crate::paths::{home, name_of};
use crate::state::App;
use crate::storage::saved::saved_path;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Emitter, Manager};

#[derive(Serialize, Deserialize, Clone)]
pub(crate) struct Said {
    pub(crate) key: u64,
    pub(crate) text: String,
}

pub(crate) fn said_path(app: &AppHandle) -> PathBuf {
    saved_path(app).with_file_name("statements.json")
}

pub(crate) fn read_said(app: &AppHandle) -> HashMap<String, Said> {
    std::fs::read_to_string(said_path(app)).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}

pub(crate) fn folder_key(st: &App, home: &Path, folder: &str) -> u64 {
    let p = st.prompts.lock().unwrap().iter().filter(|p| p.folder == folder).map(|p| p.at).max().unwrap_or(0);
    let e = st.events.lock().unwrap().iter().filter(|e| e.folder == folder && e.cmd.is_some()).map(|e| e.at).max().unwrap_or(0);
    let chat = registry::saved_in(home, folder, 1).first().map_or(0, |s| s.at);
    p.max(e).max(chat)
}

// ponytail: one haiku call per folder whose work changed since its last statement, oldest work never re-sent.
#[tauri::command]
pub(crate) async fn statements(app: AppHandle, folders: Vec<String>, harness: String) -> Result<(), String> {
    let mut cache = read_said(&app);
    for folder in folders {
        let st = app.state::<App>();
        let key = folder_key(&st, &home(), &folder);
        if cache.get(&folder).is_some_and(|s| s.key == key && key != 0) {
            continue;
        }
        let facts = {
            let last = st.events.lock().unwrap().iter().rev().find(|e| e.folder == folder && e.cmd.is_some()).map(|e| (e.cmd.clone().unwrap_or_default(), e.at));
            let f = folder.clone();
            let git = tauri::async_runtime::spawn_blocking(move || {
                os::command(git()?).args(["--no-optional-locks", "-C", &f, "status", "--porcelain", "--branch"]).output().ok()
                    .filter(|o| o.status.success()).and_then(|o| git_brief(&String::from_utf8_lossy(&o.stdout)))
            }).await.ok().flatten();
            fact_line(git, last.as_ref().map(|(c, at)| (c.as_str(), *at)), now())
        };
        let text = if key == 0 || harness.is_empty() { None } else { asked_statement(&st, &folder, &harness).await };
        let Some(text) = text else {
            if !facts.is_empty() {
                let _ = app.emit("said", (&folder, &facts));
            }
            continue;
        };
        let _ = app.emit("said", (&folder, &text));
        cache.insert(folder, Said { key, text });
        let _ = std::fs::write(said_path(&app), serde_json::to_string(&cache).unwrap_or_default());
    }
    Ok(())
}

async fn asked_statement(st: &App, folder: &str, harness: &str) -> Option<String> {
    let prompts: Vec<String> = st.prompts.lock().unwrap().iter().filter(|p| p.folder == folder).rev().take(12).map(|p| format!("- asked: {}", p.text.chars().take(240).collect::<String>())).collect();
    let cmds: Vec<String> = st.events.lock().unwrap().iter().rev().filter(|e| e.folder == folder).filter_map(|e| e.cmd.clone()).take(10).map(|c| format!("- ran: {c}")).collect();
    let chats: Vec<String> = registry::saved_in(&home(), folder, 3).into_iter().rev().map(|s| format!("- chatted with an agent: {}", s.name.chars().take(240).collect::<String>())).collect();
    let lines: Vec<String> = prompts.into_iter().rev().chain(cmds.into_iter().rev()).chain(chats).collect();
    let prompt = format!(
        "This is what someone did in their project folder \"{}\", oldest first:\n{}\n\nWrite one sentence that tells them, when they come back, where this work stands: what they were after, and the last concrete thing that happened. Name one real fact from the list. Say only what the list proves. No preamble, no quotes, no markdown, under 26 words.",
        name_of(folder),
        lines.join("\n")
    );
    let h = harness.to_string();
    let text = tauri::async_runtime::spawn_blocking(move || ask_harness(&h, &prompt)).await.ok()?.ok()?;
    Some(text.lines().next().unwrap_or("").trim().to_string()).filter(|t| !t.is_empty())
}

pub fn fact_line(git: Option<(String, usize, usize)>, last: Option<(&str, u64)>, now_ms: u64) -> String {
    let mut parts = Vec::new();
    if let Some((_, dirty, _)) = &git {
        parts.push(if *dirty == 0 { "clean".to_string() } else { format!("{dirty} uncommitted") });
    }
    if let Some((_, _, ahead @ 1..)) = &git {
        parts.push(format!("{ahead} unpushed"));
    }
    if let Some((cmd, at)) = last {
        parts.push(format!("ran {cmd} {}", ago(now_ms, at)));
    }
    if let Some((branch, _, _)) = git.filter(|g| !g.0.is_empty()) {
        parts.push(branch);
    }
    parts.join(" · ")
}

#[cfg(test)]
mod tests {
    use super::*;


    #[test]
    fn fact_line_joins_what_is_known() {
        let now = 10 * crate::clock::HOUR_MS;
        assert_eq!(fact_line(Some(("feat/x".into(), 3, 0)), Some(("bun dev", now - 2 * crate::clock::HOUR_MS)), now), "3 uncommitted · ran bun dev 2h ago · feat/x");
        assert_eq!(fact_line(Some(("main".into(), 0, 1)), None, now), "clean · 1 unpushed · main");
        assert_eq!(fact_line(None, Some(("ls", now - 30_000)), now), "ran ls just now");
        assert_eq!(fact_line(None, None, now), "");
    }

    #[test]
    fn a_newer_agent_chat_in_a_folder_makes_last_time_stale() {
        let home = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(home.path().join(".codex")).unwrap();
        let db = rusqlite::Connection::open(home.path().join(".codex/state_5.sqlite")).unwrap();
        db.execute_batch(
            "create table threads (id text, cwd text, name text, title text, first_user_message text, updated_at_ms integer, updated_at integer, rollout_path text, archived integer);
             insert into threads values ('t1', '/p/alpha', '', '', 'fix the login bug', 9000, 9, '/r/t1', 0);",
        ).unwrap();
        let st = App::default();
        st.events.lock().unwrap().push(crate::storage::activity::Event { at: 100, folder: "/p/alpha".into(), cmd: Some("codex resume t0".into()) });
        assert_eq!(folder_key(&st, home.path(), "/p/alpha"), 9000);
        assert_eq!(folder_key(&st, home.path(), "/p/beta"), 0);
    }

}
