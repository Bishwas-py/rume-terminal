use crate::os::{self, Slash};
use crate::intent::act::{self, Act, Here, Needs};
use crate::intent::matcher::{Matcher, Ranked};
use crate::intent::settings_words::{imperative, settings_patch, SETTINGS_SAYS};
use crate::paths::real_links;
use crate::projects::tooling::project_tools;
use crate::git::git_in;
use crate::paths::{home, or_home};
use crate::storage::saved::saved_path;
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use tauri::AppHandle;

static MATCHER: std::sync::OnceLock<Mutex<Matcher>> = std::sync::OnceLock::new();

fn taught_path(app: &AppHandle) -> PathBuf {
    saved_path(app).with_file_name("taught.json")
}

fn read_taught(app: &AppHandle) -> Vec<(String, String)> {
    std::fs::read_to_string(taught_path(app)).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}

fn matcher(app: &AppHandle) -> &'static Mutex<Matcher> {
    MATCHER.get_or_init(|| Mutex::new(Matcher::with(&read_taught(app))))
}

fn listening_ports(dir: &Path) -> Vec<u16> {
    let listening = os::listening();
    let cwds = os::cwd_of(&listening.keys().copied().collect::<Vec<_>>());
    let (h, here) = (home().slash(), dir.slash());
    let mut ports: Vec<(bool, u16)> = listening.iter()
        .filter_map(|(pid, ps)| cwds.get(pid).filter(|c| Path::new(c).starts_with(&h) && **c != h).map(|c| { let away = !Path::new(c).starts_with(&here); ps.iter().map(move |p| (away, *p)) }))
        .flatten().collect();
    ports.sort();
    ports.dedup_by_key(|p| p.1);
    ports.into_iter().map(|p| p.1).collect()
}

fn installed_apps() -> Vec<String> {
    os::apps()
}

pub(crate) fn here_in(folder: &str, projects: Vec<String>, seen: Vec<String>, needs: Needs) -> Here {
    let dir = PathBuf::from(or_home(folder.into()));
    let mut h = Here { folder: folder.into(), seen: real_links(seen, &home()), projects, win: os::WINDOWS, ..Default::default() };
    if needs.git {
        let git = git_in(&dir);
        h.git = crate::git::git().is_some();
        h.repo = !git(&["rev-parse", "--git-dir"]).is_empty();
        if h.repo {
            h.branch = git(&["branch", "--show-current"]);
            h.upstream = !git(&["rev-parse", "--abbrev-ref", "@{u}"]).is_empty();
            h.remote = git(&["remote", "get-url", "origin"]);
            h.dirty = git(&["status", "--porcelain"]).lines().filter_map(|l| l.get(3..)).map(|p| p.rsplit(" -> ").next().unwrap_or(p).trim_matches('"').to_string()).collect();
            h.branches = git(&["branch", "--format=%(refname:short)"]).lines().map(str::to_string).collect();
        }
    }
    if needs.ports { h.ports = listening_ports(&dir); }
    if needs.apps { h.apps = installed_apps(); }
    if needs.tools { h.tools = project_tools(&dir); }
    h
}

fn resolve_here(id: &str, request: &str, folder: &str, projects: Vec<String>, seen: Vec<String>) -> Act {
    act::resolve(id, request, &here_in(folder, projects, seen, act::needs(id)))
}

#[derive(Serialize)]
pub(crate) struct Understood {
    id: String,
    act: Option<Act>,
    unsure: Vec<Ranked>,
}

#[tauri::command]
pub(crate) fn phrases(app: AppHandle, scope: String) -> Vec<String> {
    match scope.as_str() {
        "settings" => SETTINGS_SAYS.iter().map(|s| s.to_string()).collect(),
        "command" => matcher(&app).lock().unwrap().phrases().into_iter().map(|(_, s)| s).collect(),
        _ => Vec::new(),
    }
}

#[tauri::command]
pub(crate) fn is_action(app: AppHandle, query: String) -> Option<&'static str> {
    if settings_patch(&query, &serde_json::json!({}), &[]).is_some_and(|p| p.as_object().is_some_and(|o| !o.is_empty())) {
        return Some("settings");
    }
    (imperative(&query) || matcher(&app).lock().unwrap().pick(&query).is_ok()).then_some("command")
}

#[tauri::command]
pub(crate) async fn understand(app: AppHandle, request: String, folder: String, projects: Vec<String>, seen: Vec<String>) -> Result<Understood, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let picked = matcher(&app).lock().unwrap().pick(&request);
        match picked {
            Ok(r) => Understood { act: Some(resolve_here(&r.id, &request, &folder, projects, seen)), id: r.id, unsure: Vec::new() },
            Err(unsure) => Understood { id: String::new(), act: None, unsure },
        }
    })
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
pub(crate) async fn teach(app: AppHandle, request: String, id: String, folder: String, projects: Vec<String>, seen: Vec<String>) -> Result<Act, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let mut taught = read_taught(&app);
        taught.retain(|(t, _)| t != &request);
        taught.push((request.clone(), id.clone()));
        let _ = std::fs::write(taught_path(&app), serde_json::to_string(&taught).unwrap_or_default());
        *matcher(&app).lock().unwrap() = Matcher::with(&taught);
        resolve_here(&id, &request, &folder, projects, seen)
    })
    .await
    .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_action_bar_knows_which_os_it_builds_commands_for() {
        assert_eq!(here_in("", vec![], vec![], Needs::default()).win, os::WINDOWS);
    }
}
