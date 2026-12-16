mod agents;
mod answers;
mod clock;
mod expiring;
mod files;
mod git;
mod intent;
mod os;
mod paths;
mod projects;
mod screen_text;
mod search;
mod secrets;
mod shell_history;
mod shell_words;
mod short_text;
mod storage;
mod system;
mod terminal;
#[cfg(test)]
mod test_folders;
mod themes;

use os::{Shell, Slash};
use agents::registry;
use agents::tabs::procs;
use files::project_files;
use agents::asking::{ask_harness, bullets, harness};
use terminal::pty;

use agents::sessions::{parse_history, recent_sessions, session_hits, usual_folders, Kept, Prompt, RecentFolder};
use files::{is_ignored, rank_files};
use git::{git_brief, pick_git, repo_in};
use paths::{name_of, nearest_dir, path_slug, real_links};
use projects::detect::{all_projects, common_roots, first_folders, is_root, project_count, shared_parents, Child};
use projects::icons::find_icon;
use projects::identity::{category, describe, project_id};
use projects::moves::find_moved;
use projects::statements::fact_line;
use projects::tooling::project_hints;
use search::{search, task_items, Item};
use secrets::masked;
use shell_history::{parse_shell_history, replay};
use shell_words::bare_command;
use short_text::{cap_about, ABOUT_MAX};
use storage::activity::{relink_lines, Event};
use storage::app_files::move_old_data;
use system::process::parse_lsof_files;
use terminal::runs::{live_line, run_key};
use terminal::suggestions::{needs_ok, suggest};
use terminal::tasks::{find_tasks, Task};
use terminal::typed_line::feed_input;
use themes::import::theme_from;
use portable_pty::MasterPty;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};
use tauri::menu::{Menu, MenuBuilder, MenuItemBuilder, SubmenuBuilder};
use tauri::{AppHandle, Emitter, Manager, State};

struct Session {
    writer: Box<dyn Write + Send>,
    master: Box<dyn MasterPty + Send>,
    child: Box<dyn portable_pty::Child + Send + Sync>,
    line: String,
    folder: String,
    backlog: Arc<pty::Backlog>,
}

fn tab_folder(st: &App, id: &str) -> String {
    st.sessions.lock().unwrap().get(id).map_or_else(|| id.split('\u{1}').next().unwrap_or(id).to_string(), |s| s.folder.clone())
}

#[derive(Default)]
struct App {
    sessions: Mutex<HashMap<String, Session>>,
    last_cmd: Arc<Mutex<HashMap<String, String>>>,
    watchers: Mutex<HashMap<String, notify::RecommendedWatcher>>,
    prompts: Mutex<Vec<Prompt>>,
    events: Mutex<Vec<Event>>,
    runs: Mutex<HashMap<String, Run>>,
    ready: Mutex<Option<Option<String>>>,
    titles: Mutex<HashMap<PathBuf, (std::time::SystemTime, Kept)>>,
    history_at: Mutex<Vec<Option<std::time::SystemTime>>>,
}

fn history_files() -> Vec<PathBuf> {
    let h = home();
    registry::ALL.iter().filter_map(|x| Some(x.root(&h).join(x.history?))).filter(|p| p.is_file()).collect()
}

fn read_histories() -> (Vec<RecentFolder>, Vec<Prompt>, Vec<Option<std::time::SystemTime>>) {
    let (mut folders, mut prompts, mut stamps) = (Vec::new(), Vec::new(), Vec::new());
    for file in history_files() {
        stamps.push(file.metadata().and_then(|m| m.modified()).ok());
        let (f, p) = parse_history(&std::fs::read_to_string(&file).unwrap_or_default());
        folders.extend(f);
        prompts.extend(p);
    }
    folders.sort_by(|a, b| b.at.cmp(&a.at));
    (folders, prompts, stamps)
}

fn fresh_prompts(st: &App) {
    let now: Vec<_> = history_files().iter().map(|f| f.metadata().and_then(|m| m.modified()).ok()).collect();
    let mut seen = st.history_at.lock().unwrap();
    if *seen != now {
        let (_, prompts, stamps) = read_histories();
        *seen = stamps;
        *st.prompts.lock().unwrap() = prompts;
    }
}

fn kept_sessions(st: &App) -> HashMap<String, Kept> {
    let h = home();
    let mut cache = st.titles.lock().unwrap();
    registry::newest_each(registry::with_sessions(&h).flat_map(|x| x.kept(&h, &mut cache)).collect::<Vec<_>>())
}

fn recent_commands(st: &App, bin: &str) -> Vec<String> {
    let events = st.events.lock().unwrap();
    let mut out: Vec<String> = events.iter().rev().filter_map(|e| e.cmd.clone()).filter(|c| c.split_whitespace().next() == Some(bin)).take(20).collect();
    out.reverse();
    out
}

fn alive(pid: u32) -> bool {
    std::process::Command::new("kill").args(["-0", &pid.to_string()]).status().is_ok_and(|s| s.success())
}

#[tauri::command]
fn resume_for(st: State<App>, session: String) -> Result<(String, Option<u32>), String> {
    let h = home();
    let kept = kept_sessions(&st).remove(&session).ok_or("that session is gone")?;
    let agent = registry::named(&kept.harness).ok_or("unknown agent")?;
    let recent = recent_commands(&st, agent.bin);
    let cmd = agent.resume_command(&recent.iter().map(String::as_str).collect::<Vec<_>>(), &session).ok_or(format!("{} can't resume a session", agent.bin))?;
    Ok((cmd, agent.live_pid(&h, &session).filter(|p| alive(*p))))
}

struct Run {
    view: RunView,
    child: std::process::Child,
}

#[derive(Serialize, Clone)]
struct RunView {
    id: String,
    key: String,
    title: String,
    cmd: String,
    folder: String,
    at: u64,
    log: String,
    doing: String,
}

#[derive(Serialize)]
struct RunOut {
    run: RunView,
    already: bool,
    done: bool,
    ok: bool,
    output: String,
}


fn activity_path(app: &AppHandle) -> PathBuf {
    saved_path(app).with_file_name("activity.jsonl")
}

fn record(app: &AppHandle, st: &App, folder: &str, cmd: Option<String>) {
    let e = Event { at: now(), folder: folder.into(), cmd };
    if let (Ok(line), Ok(mut f)) = (serde_json::to_string(&e), std::fs::OpenOptions::new().create(true).append(true).open(activity_path(app))) {
        let _ = writeln!(f, "{line}");
    }
    st.events.lock().unwrap().push(e);
}

#[derive(Serialize, Deserialize, Clone)]
struct Entry {
    text: String,
    folder: String,
    at: u64,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    image: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    images: Vec<String>,
}

#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
struct Saved {
    notes: Vec<String>,
    log: Vec<Entry>,
    folders: Vec<String>,
    roots: Vec<String>,
    not_roots: Vec<String>,
    theme: String,
    indexed: bool,
    settings: Settings,
    hidden: Vec<String>,
    seeded: bool,
    ids: HashMap<String, String>,
    lost: Vec<String>,
}

fn notes_files() -> Vec<&'static str> {
    std::iter::once("AGENTS.md").chain(registry::notes_files()).collect()
}

#[derive(Serialize)]
struct Folder {
    path: String,
    name: String,
    last: String,
    at: u64,
    icon: Option<String>,
    category: String,
    harness: String,
    root: bool,
    said: Option<String>,
    pinned: bool,
    missing: bool,
}

impl Folder {
    fn new(path: &str, last: String, at: u64, harness: &str) -> Self {
        Folder { path: path.into(), name: name_of(path), last, at, icon: None, category: String::new(), harness: harness.into(), root: false, said: None, pinned: false, missing: false }
    }
}

#[derive(Serialize, Deserialize, Clone)]
struct Said {
    key: u64,
    text: String,
}

fn said_path(app: &AppHandle) -> PathBuf {
    saved_path(app).with_file_name("statements.json")
}

fn read_said(app: &AppHandle) -> HashMap<String, Said> {
    std::fs::read_to_string(said_path(app)).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}

#[derive(Serialize)]
struct Loaded {
    folders: Vec<Folder>,
    log: Vec<Entry>,
    harness: String,
    indexed: bool,
    settings: Settings,
    moved: Vec<(String, String)>,
}

fn rename_key<T>(map: &mut HashMap<String, T>, old: &str, new: &str) {
    if let Some(v) = map.remove(old) {
        map.insert(new.to_string(), v);
    }
}

fn relink(app: &AppHandle, st: &App, saved: &mut Saved, old: &str, new: &str) {
    for p in saved.folders.iter_mut().chain(saved.roots.iter_mut()).filter(|p| *p == old) {
        *p = new.to_string();
    }
    rename_key(&mut saved.ids, old, new);
    for e in saved.log.iter_mut().filter(|e| e.folder == old) {
        e.folder = new.to_string();
    }
    for e in st.events.lock().unwrap().iter_mut().filter(|e| e.folder == old) {
        e.folder = new.to_string();
    }
    if let Ok(text) = std::fs::read_to_string(activity_path(app)) {
        let _ = std::fs::write(activity_path(app), relink_lines(&text, old, new));
    }
    let mut said = read_said(app);
    rename_key(&mut said, old, new);
    let _ = std::fs::write(said_path(app), serde_json::to_string(&said).unwrap_or_default());
    let mut abouts: HashMap<String, String> = std::fs::read_to_string(abouts_path(app)).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
    rename_key(&mut abouts, old, new);
    let _ = std::fs::write(abouts_path(app), serde_json::to_string(&abouts).unwrap_or_default());
}


#[derive(Serialize, Clone)]
struct Asset {
    folder: String,
    path: String,
    name: String,
    kind: String,
    size: u64,
    at: u64,
    by: String,
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

fn home() -> PathBuf {
    dirs::home_dir().unwrap_or_else(|| PathBuf::from("/"))
}

fn saved_path(app: &AppHandle) -> PathBuf {
    let dir = app.path().app_data_dir().unwrap_or_else(|_| home().join(".rume"));
    let _ = std::fs::create_dir_all(&dir);
    dir.join("saved.json")
}

fn read_saved(app: &AppHandle) -> Saved {
    parse_saved_on(os::WINDOWS, &std::fs::read_to_string(saved_path(app)).unwrap_or_default())
}

fn parse_saved_on(win: bool, json: &str) -> Saved {
    let mut s: Saved = serde_json::from_str(json).unwrap_or_default();
    for p in s.folders.iter_mut().chain(s.roots.iter_mut()).chain(s.hidden.iter_mut()) {
        *p = os::slash_on(win, p);
    }
    s
}

fn write_saved(app: &AppHandle, s: &Saved) -> Result<(), String> {
    std::fs::write(saved_path(app), serde_json::to_string_pretty(s).map_err(|e| e.to_string())?).map_err(|e| e.to_string())
}

fn shell() -> String {
    static SHELL: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    SHELL.get_or_init(os::shell).clone()
}

fn shell_name() -> String {
    Shell::label(&shell())
}

fn in_shell(cmd: &str) -> std::process::Command {
    let sh = shell();
    let mut c = os::command(&sh);
    c.args(Shell::of(&sh).run(cmd));
    c
}

fn bin_dirs() -> Vec<PathBuf> {
    let h = home();
    let mut dirs: Vec<PathBuf> = [".local/bin", ".bun/bin", ".npm-global/bin", ".cargo/bin"].iter().map(|p| h.join(p)).collect();
    dirs.extend(registry::bin_dirs(&h));
    dirs.extend(os::system_bins());
    dirs.extend(std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()));
    dirs
}

// ponytail: the first installed agent that can answer, in registry order; true "last used" needs per-session tracking of which agent ran.
#[tauri::command]
fn load(app: AppHandle, st: State<App>) -> Loaded {
    let mut saved = read_saved(&app);
    if !saved.notes.is_empty() {
        let old: Vec<Entry> = saved.notes.drain(..).map(|text| Entry { text, folder: String::new(), at: now(), image: String::new(), images: Vec::new() }).collect();
        saved.log.extend(old);
        let _ = write_saved(&app, &saved);
    }
    let (recent, prompts, stamps) = read_histories();
    *st.history_at.lock().unwrap() = stamps;
    *st.prompts.lock().unwrap() = prompts;
    let agent = harness();
    let warm = app.clone();
    std::thread::spawn(move || { kept_sessions(&warm.state::<App>()); });
    let activity = std::fs::read_to_string(activity_path(&app)).unwrap_or_default();
    let lines: Vec<&str> = activity.lines().collect();
    *st.events.lock().unwrap() = lines[lines.len().saturating_sub(20_000)..].iter().filter_map(|l| serde_json::from_str(l).ok()).collect();
    let h = home();
    let hs = h.slash();
    if !saved.seeded {
        let first: Vec<String> = recent.iter().map(|r| r.path.clone())
            .filter(|p| !saved.hidden.contains(p) && !saved.folders.contains(p) && Path::new(p).is_dir() && !is_root(Path::new(p), &h))
            .take(3).collect();
        saved.folders.extend(first);
        saved.seeded = true;
        let _ = write_saved(&app, &saved);
    }
    let (mut moved, mut changed) = (Vec::new(), false);
    for p in saved.folders.clone() {
        let path = Path::new(&p);
        if path.is_dir() {
            if let Some(id) = project_id(path).filter(|id| saved.ids.get(&p) != Some(id)) {
                saved.ids.insert(p, id);
                changed = true;
            }
        } else if !saved.lost.contains(&p) {
            changed = true;
            match find_moved(path, saved.ids.get(&p).map(String::as_str), &h, &saved.folders) {
                Some(new) => {
                    let new = new.slash();
                    relink(&app, &st, &mut saved, &p, &new);
                    moved.push((p, new));
                }
                None => saved.lost.push(p),
            }
        }
    }
    if changed {
        let _ = write_saved(&app, &saved);
    }
    let sh = shell_name();
    let sh = sh.as_str();
    let mut folders = vec![Folder { root: true, name: "~".into(), ..Folder::new(&hs, String::new(), 0, sh) }];
    let own = saved_path(&app).parent().map(|d| d.slash()).unwrap_or_default();
    let shown = |p: &String| !saved.hidden.contains(p) && (own.is_empty() || !p.starts_with(&own));
    folders.extend(saved.roots.iter().filter(|p| **p != hs && shown(p)).map(|p| Folder { root: true, ..Folder::new(p, String::new(), 0, sh) }));
    folders.extend(saved.folders.iter().filter(|p| shown(p) && !folders.iter().any(|f| &f.path == *p)).map(|p| Folder { missing: !Path::new(p).is_dir(), ..Folder::new(p, String::new(), now(), sh) }).collect::<Vec<_>>());
    for r in recent.into_iter().filter(|r| shown(&r.path) && Path::new(&r.path).is_dir()).take(30) {
        if let Some(f) = folders.iter_mut().find(|f| f.path == r.path) {
            if f.at < r.at {
                (f.last, f.at) = (r.last, r.at);
            }
            continue;
        }
        let root = !saved.not_roots.contains(&r.path) && is_root(Path::new(&r.path), &h);
        folders.push(Folder { root, ..Folder::new(&r.path, r.last, r.at, if root { sh } else { &agent }) });
    }
    let projects: Vec<&str> = folders.iter().filter(|f| !f.root && !f.missing).map(|f| f.path.as_str()).collect();
    let usual = common_roots(&h).into_iter().map(|p| p.slash());
    let mut seen = std::collections::HashSet::new();
    let mut found: Vec<String> = shared_parents(&projects).into_iter().chain(usual)
        .filter(|p| seen.insert(p.to_lowercase()) && *p != hs && shown(p) && !saved.not_roots.contains(p) && !folders.iter().any(|f| f.path == *p) && is_root(Path::new(p), &h))
        .collect();
    found.sort_by_cached_key(|p| std::cmp::Reverse(project_count(Path::new(p))));
    let at = folders.iter().take_while(|f| f.root).count();
    for (i, p) in found.iter().enumerate() {
        folders.insert(at + i, Folder { root: true, ..Folder::new(p, String::new(), 0, sh) });
    }
    let said = read_said(&app);
    for f in folders.iter_mut().filter(|f| !f.root) {
        f.icon = find_icon(Path::new(&f.path)).map(|p| p.slash());
        f.category = category(Path::new(&f.path)).into();
        f.said = said.get(&f.path).map(|s| s.text.clone());
        f.pinned = saved.folders.contains(&f.path);
    }
    Loaded { folders, log: saved.log, harness: harness(), indexed: saved.indexed, settings: saved.settings, moved }
}

fn folder_key(st: &App, home: &Path, folder: &str) -> u64 {
    let p = st.prompts.lock().unwrap().iter().filter(|p| p.folder == folder).map(|p| p.at).max().unwrap_or(0);
    let e = st.events.lock().unwrap().iter().filter(|e| e.folder == folder && e.cmd.is_some()).map(|e| e.at).max().unwrap_or(0);
    let chat = registry::saved_in(home, folder, 1).first().map_or(0, |s| s.at);
    p.max(e).max(chat)
}

// ponytail: one haiku call per folder whose work changed since its last statement, oldest work never re-sent.
#[tauri::command]
async fn statements(app: AppHandle, folders: Vec<String>, harness: String) -> Result<(), String> {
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

#[derive(Serialize, Clone)]
struct Step {
    label: String,
    detail: String,
}

#[tauri::command]
async fn index(app: AppHandle) -> Result<(), String> {
    let step = |label: &str, detail: String| {
        let _ = app.emit("index-step", Step { label: label.into(), detail });
        std::thread::sleep(std::time::Duration::from_millis(450));
    };
    let h = home();
    let sh = shell_name();
    let files: Vec<PathBuf> = [".zsh_history", ".bash_history", ".local/share/fish/fish_history", "AppData/Roaming/Microsoft/Windows/PowerShell/PSReadLine/ConsoleHost_history.txt"].iter().map(|f| h.join(f)).filter(|p| p.is_file()).collect();
    step("finding your shell", format!("{sh}, {} history file{}", files.len(), if files.len() == 1 { "" } else { "s" }));
    let mut cmds: Vec<(u64, String)> = files.iter().flat_map(|f| parse_shell_history(&String::from_utf8_lossy(&std::fs::read(f).unwrap_or_default()))).collect();
    let n = cmds.len() as u64;
    let start = now().saturating_sub(n * 60_000);
    for (i, c) in cmds.iter_mut().enumerate() {
        if c.0 == 0 {
            c.0 = start + i as u64 * 60_000;
        }
    }
    step("reading your history", format!("{n} commands"));
    let st = app.state::<App>();
    let mut known: Vec<PathBuf> = st.prompts.lock().unwrap().iter().map(|p| PathBuf::from(&p.folder)).collect();
    known.sort();
    known.dedup();
    let parents: Vec<PathBuf> = known.iter().filter_map(|k| k.parent().map(Path::to_path_buf)).collect();
    for p in parents {
        known.extend(std::fs::read_dir(&p).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_dir()));
    }
    known.sort();
    known.dedup();
    let events = replay(&cmds, &h, &known);
    let placed = events.iter().filter(|e| !e.folder.is_empty()).map(|e| e.folder.clone()).collect::<std::collections::HashSet<_>>();
    step("following every cd", format!("{} folders placed", placed.len()));
    let prompts = st.prompts.lock().unwrap().len();
    step("reading agent sessions", format!("{prompts} prompts"));
    let scripts = known.iter().filter(|k| !project_hints(k).is_empty()).count();
    step("reading project scripts", format!("{scripts} projects"));
    let body: String = events.iter().filter_map(|e| serde_json::to_string(e).ok()).map(|l| l + "\n").collect();
    std::fs::write(activity_path(&app), body).map_err(|e| e.to_string())?;
    *st.events.lock().unwrap() = events;
    let mut s = read_saved(&app);
    if !s.indexed && s.folders.len() < 3 {
        let chats: Vec<(String, u64)> = st.prompts.lock().unwrap().iter().map(|p| (p.folder.clone(), p.at))
            .chain(kept_sessions(&st).into_values().map(|k| (k.folder, k.at))).collect();
        let more: Vec<String> = first_folders(&st.events.lock().unwrap(), &chats, &h, 3 + s.folders.len())
            .into_iter().filter(|p| !s.folders.contains(p) && !s.hidden.contains(p)).take(3 - s.folders.len()).collect();
        s.folders.extend(more);
    }
    s.indexed = true;
    write_saved(&app, &s)?;
    step("ranking", "done".into());
    Ok(())
}

#[derive(Serialize)]
struct Pick {
    cmd: String,
    why: String,
}

fn picks_for(st: &App, folder: &str, prev: Option<&str>) -> Vec<Pick> {
    let events = st.events.lock().unwrap();
    let runs = |c: &str| events.iter().filter(|e| e.folder == folder && e.cmd.as_deref().is_some_and(|x| x.split_whitespace().eq(c.split_whitespace()))).count();
    let mut picks: Vec<Pick> = suggest(&events, folder, prev, now(), 4)
        .into_iter()
        .map(|cmd| {
            let n = runs(&cmd);
            let why = if n == 0 { "from your other folders".into() } else if prev.is_some() { format!("usually next, {n}× here") } else { format!("ran {n}× here") };
            Pick { cmd, why }
        })
        .collect();
    let borrowed: Vec<Pick> = picks.iter().position(|p| p.why.starts_with("from")).map(|i| picks.split_off(i)).unwrap_or_default();
    for cmd in project_hints(Path::new(folder)) {
        if picks.len() < 4 - usize::from(!borrowed.is_empty()) && !picks.iter().chain(&borrowed).any(|p| p.cmd == cmd) {
            let why = match cmd.split(' ').next() {
                Some("cargo") => "Cargo.toml",
                Some("make") => "Makefile",
                Some("docker") => "compose file",
                Some("git") => "git repo",
                _ => "package.json",
            };
            picks.push(Pick { cmd, why: why.into() });
        }
    }
    picks.extend(borrowed);
    if git().is_none() {
        picks.retain(|p| p.cmd.split_whitespace().next() != Some("git"));
    }
    picks.truncate(4);
    picks
}

#[tauri::command]
fn suggest_now(st: State<App>, id: String) -> Vec<Pick> {
    let folder = tab_folder(&st, &id);
    let prev = st.last_cmd.lock().unwrap().get(&folder).cloned();
    picks_for(&st, &folder, prev.as_deref())
}

#[tauri::command]
fn save_image(app: AppHandle, bytes: Vec<u8>, ext: String) -> Result<String, String> {
    let ext: String = ext.chars().filter(|c| c.is_ascii_alphanumeric()).take(5).collect();
    let dir = saved_path(&app).with_file_name("images");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let path = dir.join(format!("{}.{}", now(), if ext.is_empty() { "png" } else { &ext }));
    std::fs::write(&path, bytes).map_err(|e| e.to_string())?;
    Ok(path.slash())
}

#[cfg(not(windows))]
#[tauri::command]
fn dropped_paths() -> Vec<String> {
    #[cfg(target_os = "macos")]
    unsafe {
        use objc2::ClassType;
        use objc2_app_kit::{NSPasteboard, NSPasteboardNameDrag};
        use objc2_foundation::{NSArray, NSURL};
        let pb = NSPasteboard::pasteboardWithName(NSPasteboardNameDrag);
        let Some(items) = pb.readObjectsForClasses_options(&NSArray::from_slice(&[NSURL::class()]), None) else { return Vec::new() };
        items
            .iter()
            .filter_map(|i| i.downcast_ref::<NSURL>().filter(|u| u.isFileURL()).and_then(|u| u.filePathURL()).and_then(|u| u.path()))
            .map(|p| p.to_string())
            .collect()
    }
    #[cfg(not(target_os = "macos"))]
    Vec::new()
}

// The page posts the dropped files just before asking, and the message may land a moment after the ask.
// Off the main thread: WebView2 hands over the message there.
#[cfg(windows)]
#[tauri::command]
async fn dropped_paths() -> Vec<String> {
    tauri::async_runtime::spawn_blocking(|| {
        for _ in 0..40 {
            if let Some(paths) = os::DROPPED.lock().unwrap().take() {
                return paths;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        Vec::new()
    }).await.unwrap_or_default()
}

#[tauri::command]
fn copy_image(path: String) -> Result<(), String> {
    os::copy_image(&path)
}

#[tauri::command]
fn save_log(app: AppHandle, log: Vec<Entry>) -> Result<(), String> {
    let mut s = read_saved(&app);
    s.log = log;
    write_saved(&app, &s)
}

static QUESTIONS: std::sync::OnceLock<intent::matcher::Matcher> = std::sync::OnceLock::new();

fn pasted_images(folders: &[String]) -> Vec<(String, u64, String)> {
    let prefixes: Vec<&str> = registry::ALL.iter().filter_map(|h| h.images).collect();
    let mut roots = vec![PathBuf::from("/private/tmp"), std::env::temp_dir()];
    roots.dedup();
    let dirs = roots.iter().flat_map(|r| std::fs::read_dir(r).into_iter().flatten().flatten())
        .filter(|e| prefixes.iter().any(|p| e.file_name().to_string_lossy().starts_with(p)))
        .flat_map(|e| std::fs::read_dir(e.path()).into_iter().flatten().flatten());
    let mut out = Vec::new();
    for project in dirs {
        let dir_name = project.file_name().slash();
        let folder = folders.iter().find(|f| path_slug(f) == dir_name).cloned().unwrap_or_default();
        for session in std::fs::read_dir(project.path()).into_iter().flatten().flatten() {
            for img in std::fs::read_dir(session.path().join("images")).into_iter().flatten().flatten() {
                let at = img.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_millis() as u64);
                out.push((img.path().slash(), at, folder.clone()));
            }
        }
    }
    out
}

#[tauri::command]
async fn answer_here(app: AppHandle, query: String, folder: String, today: u64, made: Vec<(String, u64, String)>) -> Option<answers::Answer> {
    let st = app.state::<App>();
    let (events, prompts) = (st.events.lock().unwrap().clone(), st.prompts.lock().unwrap().clone());
    tauri::async_runtime::spawn_blocking(move || {
        let mut folders: Vec<String> = events.iter().map(|e| e.folder.clone()).chain(prompts.iter().map(|p| p.folder.clone())).collect();
        folders.sort();
        folders.dedup();
        let images = pasted_images(&folders);
        let k = answers::Known { now: now(), today, here: or_home(folder), folders, events, prompts, images, made };
        answers::answer(QUESTIONS.get_or_init(answers::questions), &query, &k)
    })
    .await
    .ok()
    .flatten()
}


fn stash(file: &Path, page: &str) {
    let _ = std::fs::write(file, page);
}

fn unstash(file: &Path) -> Option<String> {
    let page = std::fs::read_to_string(file).ok();
    let _ = std::fs::remove_file(file);
    page
}

fn page_path(app: &AppHandle) -> PathBuf {
    saved_path(app).with_file_name("page.json")
}

// WebView2 can drop local storage it has not written to disk yet when the app exits, so the page hands it over first
#[tauri::command]
fn quit_now(app: AppHandle, page: Option<String>) {
    if let Some(p) = page {
        stash(&page_path(&app), &p);
    }
    app.exit(0);
}

#[tauri::command]
fn kept_page(app: AppHandle) -> Option<String> {
    unstash(&page_path(&app))
}

#[tauri::command]
async fn projects(st: State<'_, App>, roots: Vec<String>, known: Vec<String>) -> Result<Vec<Child>, ()> {
    let mut last: HashMap<String, u64> = HashMap::new();
    for (f, at) in st.prompts.lock().unwrap().iter().map(|p| (&p.folder, p.at)).chain(st.events.lock().unwrap().iter().map(|e| (&e.folder, e.at))) {
        let v = last.entry(f.clone()).or_default();
        *v = (*v).max(at);
    }
    tauri::async_runtime::spawn_blocking(move || {
        let roots: Vec<&Path> = roots.iter().map(Path::new).collect();
        let mut out = all_projects(&roots, &known);
        for c in &mut out {
            c.at = c.at.max(last.get(&c.path).copied().unwrap_or(0));
        }
        out.sort_by(|a, b| b.at.cmp(&a.at));
        out
    })
    .await
    .map_err(|_| ())
}


#[tauri::command]
async fn clone_repo(text: String, root: String) -> Result<Option<String>, String> {
    let Some((url, name)) = repo_in(&text) else { return Ok(None) };
    let path = Path::new(&root).join(&name);
    if path.is_dir() {
        return Ok(Some(path.slash()));
    }
    let bin = git().ok_or_else(|| os::no_git(os::WINDOWS))?;
    let (r, n) = (root.clone(), name.clone());
    let out = tauri::async_runtime::spawn_blocking(move || {
        os::command(bin).args(["clone", &url, &n]).current_dir(&r).output()
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| e.to_string())?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        return Err(err.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("git clone failed").trim().to_string());
    }
    Ok(Some(path.slash()))
}

fn git() -> Option<PathBuf> {
    pick_git(&os::git_candidates(), |p| p.is_file())
}

#[tauri::command]
fn git_ready() -> bool {
    git().is_some()
}

#[tauri::command]
fn install_git() -> Result<(), String> {
    os::install_git()
}

fn stdout(args: &[&str]) -> String {
    os::command(args[0]).args(&args[1..]).output().map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default()
}

fn git_in(dir: &Path) -> impl Fn(&[&str]) -> String + '_ {
    let bin = git();
    move |args: &[&str]| {
        bin.as_ref().and_then(|b| os::command(b).args(args).current_dir(dir).output().ok())
            .filter(|o| o.status.success()).map(|o| String::from_utf8_lossy(&o.stdout).trim_end().to_string()).unwrap_or_default()
    }
}

fn or_home(folder: String) -> String {
    if folder.is_empty() { home().slash() } else { folder }
}

fn folder_context(dir: &Path) -> String {
    let git = git_in(dir);
    let mut parts: Vec<String> = Vec::new();
    let status = git(&["status", "--short", "--branch"]);
    if !status.is_empty() {
        parts.push(format!("git status:\n{}", status.lines().take(40).collect::<Vec<_>>().join("\n")));
        let diff = git(&["diff", "HEAD", "--stat"]);
        if !diff.is_empty() {
            parts.push(format!("changes:\n{diff}"));
            let full = git(&["diff", "HEAD"]);
            parts.push(format!("diff (start):\n{}", full.chars().take(3000).collect::<String>()));
        }
        let remotes: Vec<String> = git(&["remote", "-v"]).lines().filter(|l| l.ends_with("(fetch)")).map(|l| masked(l.trim_end_matches(" (fetch)")).replace('\t', " ")).collect();
        if !remotes.is_empty() {
            parts.push(format!("remotes:\n{}", remotes.join("\n")));
        }
        let last = git(&["log", "-3", "--oneline"]);
        if !last.is_empty() {
            parts.push(format!("recent commits:\n{last}"));
        }
    }
    let mut files: Vec<String> = std::fs::read_dir(dir).into_iter().flatten().flatten()
        .map(|e| e.file_name().slash()).filter(|n| !n.starts_with('.')).collect();
    files.sort();
    files.truncate(40);
    parts.push(format!("files: {}", files.join(", ")));
    parts.join("\n\n")
}

#[tauri::command]
async fn command_for(request: String, folder: String, projects: Vec<String>, seen: Vec<String>, harness: String) -> Result<(String, bool), String> {
    let folder = or_home(folder);
    let reply =tauri::async_runtime::spawn_blocking(move || {
        let list: String = projects.iter().take(60).map(|p| format!("- {} ({}) {p}\n", name_of(p), category(Path::new(p)))).collect();
        let seen = real_links(seen, &home());
        let seen = if seen.is_empty() { String::new() } else {
            format!("Links and files recently shown in their terminal, newest last. Use one only when the request clearly refers to something shown there (the preview, that page, that link); otherwise ignore this list:\n{}\n\n", bullets(&seen))
        };
        let here = folder_context(Path::new(&folder));
        let (machine, sh, launch) = (os::MACHINE, shell_name(), os::launch_hint(os::WINDOWS));
        let prompt = format!(
            "You are the action bar of a {machine} terminal app. Make the request happen; never just print information.\n\
             Request: {request}\n\n\
             If it means finding or opening one of their projects, reply exactly: OPEN <absolute path>\n\
             If it means finding earlier work inside the app (a Claude session or conversation, a prompt, a note, a file), reply exactly: FIND <the few words to search for>\n\
             Otherwise reply one {sh} command that does it, run from {folder}. {launch}\n\
             Read the folder's current state below and include every step the request needs to succeed from that state, \
             chained with &&. Where a step needs words (a message, a name), write real ones from the actual content.\n\n\
             The folder right now:\n{here}\n\n\
             {seen}\
             Their projects, most recent first:\n{list}\n\
             Reply with the command only, no explanation, no markdown. Never use sudo."
        );
        ask_harness(&harness, &prompt)
    })
    .await
    .map_err(|e| e.to_string())??;
    let cmd = bare_command(&reply);
    if cmd.is_empty() { Err("no command came back".into()) } else { Ok((cmd.clone(), needs_ok(&cmd))) }
}

#[tauri::command]
async fn running_commands(st: State<'_, App>) -> Result<Vec<RunView>, ()> {
    let live: Vec<(RunView, u32)> = st.runs.lock().unwrap().values_mut()
        .filter_map(|r| matches!(r.child.try_wait(), Ok(None)).then(|| (r.view.clone(), r.child.id()))).collect();
    let mut list = tauri::async_runtime::spawn_blocking(move || {
        let home = home().slash();
        live.into_iter().map(|(mut v, pid)| {
            let tail = std::fs::read(&v.log).map(|b| String::from_utf8_lossy(&b[b.len().saturating_sub(4096)..]).into_owned()).unwrap_or_default();
            let lsof = if !tail.trim().is_empty() {
                String::new()
            } else if os::WINDOWS {
                // no lsof: the folder the run works in, written the way lsof lists it
                let tree: Vec<u32> = std::iter::once(pid).chain(procs().iter().filter(|p| p.ppid == pid).map(|p| p.pid)).collect();
                os::cwd_of(&tree).values().map(|c| format!("n{c}\n")).collect()
            } else {
                stdout(&["lsof", "-g", &pid.to_string(), "-a", "-d", "0-255", "-Fn"])
            };
            v.doing = live_line(&tail, &lsof, &home, |p| std::path::Path::new(p).is_dir());
            v
        }).collect::<Vec<_>>()
    }).await.map_err(|_| ())?;
    list.sort_by_key(|r| std::cmp::Reverse(r.at));
    Ok(list)
}

#[derive(Serialize, Deserialize, Clone)]
struct Past {
    id: String,
    at: u64,
    request: String,
    folder: String,
    cmd: String,
    state: String,
    opened: bool,
}

static PAST: Mutex<()> = Mutex::new(());

fn past_path(app: &AppHandle) -> PathBuf {
    saved_path(app).with_file_name("history.json")
}

fn read_past(app: &AppHandle) -> Vec<Past> {
    std::fs::read_to_string(past_path(app)).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}

fn change_past(app: &AppHandle, f: impl FnOnce(&mut Vec<Past>)) {
    let _held = PAST.lock().unwrap();
    let mut list = read_past(app);
    f(&mut list);
    let cut = list.len().saturating_sub(500);
    list.drain(..cut);
    let _ = std::fs::write(past_path(app), serde_json::to_string(&list).unwrap_or_default());
}

fn past_state(app: &AppHandle, id: &str, state: &str) {
    change_past(app, |l| l.iter_mut().filter(|p| p.id == id).for_each(|p| p.state = state.into()));
}

#[tauri::command]
fn history(app: AppHandle) -> Vec<Past> {
    let _held = PAST.lock().unwrap();
    read_past(&app)
}

#[tauri::command]
fn history_opened(app: AppHandle, id: String) {
    change_past(&app, |l| l.iter_mut().filter(|p| p.id == id).for_each(|p| p.opened = true));
}

#[tauri::command]
fn stop_run(app: AppHandle, st: State<'_, App>, key: String) {
    if let Some(mut r) = st.runs.lock().unwrap().remove(&key) {
        os::stop_tree(r.child.id());
        let _ = r.child.wait();
        past_state(&app, &r.view.id, "stopped");
    }
}

#[tauri::command]
async fn run_command(app: AppHandle, cmd: String, title: String, folder: String) -> Result<RunOut, String> {
    let folder = or_home(folder);
    let key = run_key(&folder, &cmd);
    let view = {
        let st = app.state::<App>();
        let mut runs = st.runs.lock().unwrap();
        if let Some(r) = runs.get_mut(&key).and_then(|r| matches!(r.child.try_wait(), Ok(None)).then_some(r)) {
            return Ok(RunOut { run: r.view.clone(), already: true, done: false, ok: true, output: String::new() });
        }
        let dir = app.path().app_data_dir().unwrap_or_else(|_| home().join(".rume")).join("runs");
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let at = now();
        let id = format!("r{at}");
        let log = dir.join(format!("{id}.log"));
        let out = std::fs::File::create(&log).map_err(|e| e.to_string())?;
        let err = out.try_clone().map_err(|e| e.to_string())?;
        let child = os::own_group(in_shell(&cmd).current_dir(&folder))
            .stdin(std::process::Stdio::null()).stdout(out).stderr(err).spawn().map_err(|e| e.to_string())?;
        let title = if title.trim().is_empty() { cmd.clone() } else { title.trim().to_string() };
        let view = RunView { id, key: key.clone(), title, cmd: cmd.clone(), folder: folder.clone(), at, log: log.slash(), doing: String::new() };
        runs.insert(key.clone(), Run { view: view.clone(), child });
        view
    };
    let entry = Past { id: view.id.clone(), at: view.at, request: view.title.clone(), folder: view.folder.clone(), cmd: view.cmd.clone(), state: "running".into(), opened: false };
    change_past(&app, |l| l.push(entry));
    let app2 = app.clone();
    let k = key.clone();
    let status = tauri::async_runtime::spawn_blocking(move || {
        for _ in 0..30 {
            let st = app2.state::<App>();
            let mut runs = st.runs.lock().unwrap();
            let Some(r) = runs.get_mut(&k) else { return None };
            if let Ok(Some(s)) = r.child.try_wait() {
                runs.remove(&k);
                return Some(s.success());
            }
            drop(runs);
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        None
    })
    .await
    .map_err(|e| e.to_string())?;
    if let Some(ok) = status {
        past_state(&app, &view.id, if ok { "ok" } else { "failed" });
    }
    if status.is_none() {
        let (app2, k, done) = (app.clone(), key.clone(), view.clone());
        std::thread::spawn(move || loop {
            std::thread::sleep(std::time::Duration::from_millis(500));
            let st = app2.state::<App>();
            let mut runs = st.runs.lock().unwrap();
            let Some(r) = runs.get_mut(&k).filter(|r| r.view.id == done.id) else { return };
            if let Ok(Some(s)) = r.child.try_wait() {
                runs.remove(&k);
                drop(runs);
                past_state(&app2, &done.id, if s.success() { "ok" } else { "failed" });
                let _ = app2.emit("run-done", (&done, s.success()));
                return;
            }
        });
    }
    let text = std::fs::read_to_string(&view.log).unwrap_or_default();
    let output = text.lines().rev().take(12).collect::<Vec<_>>().into_iter().rev().collect::<Vec<_>>().join("\n");
    Ok(RunOut { run: view, already: false, done: status.is_some(), ok: status.unwrap_or(true), output })
}

#[tauri::command]
async fn palette_home(app: AppHandle, current: String) -> Result<Vec<Item>, ()> {
    let home = tauri::async_runtime::spawn_blocking(move || {
        let st = app.state::<App>();
        let prompts = st.prompts.lock().unwrap().clone();
        let kept = kept_sessions(&st);
        let mut items: Vec<Item> = recent_sessions(&kept, 4).into_iter().map(|(id, title, k)| {
            Item { kind: "session".into(), title, sub: format!("{} · {}", k.harness, name_of(&k.folder)), folder: k.folder.clone(), path: Some(id) }
        }).collect();
        let usual: Vec<Item> = usual_folders(&prompts, now(), 6).into_iter()
            .filter(|f| *f != current && !items.iter().any(|i| i.folder == *f))
            .take(3)
            .map(|f| Item { kind: "usual".into(), title: name_of(&f), sub: "you usually work here around now".into(), folder: f, path: None })
            .collect();
        items.extend(usual);
        items
    }).await;
    Ok(home.unwrap_or_default())
}

fn recent_work(folder: &str) -> Option<String> {
    registry::saved_in(&home(), folder, 5).into_iter().find_map(|s| s.title)
        .map(|t| cap_about(&t, ABOUT_MAX)).filter(|t| !t.is_empty())
}

#[tauri::command]
fn add_folder(app: AppHandle, path: String) -> Result<(Option<String>, String), String> {
    let mut s = read_saved(&app);
    s.hidden.retain(|p| *p != path);
    if !s.folders.contains(&path) {
        s.folders.insert(0, path.clone());
    }
    write_saved(&app, &s)?;
    Ok((find_icon(Path::new(&path)).map(|p| p.slash()), category(Path::new(&path)).into()))
}

#[derive(Serialize, Deserialize, Clone)]
struct ScreenSizes {
    font_size: u8,
    panel_size: u8,
}

#[derive(Serialize, Deserialize, Clone)]
#[serde(default)]
struct Settings {
    see_through: u8,
    font_size: u8,
    panel_size: u8,
    fit_screen: bool,
    screen_sizes: std::collections::HashMap<String, ScreenSizes>,
    font: String,
    suggest_on_open: bool,
    prompt_row: bool,
    combined_tabs: bool,
    ai: bool,
    bg: String,
}

impl Default for Settings {
    fn default() -> Self {
        Settings { see_through: 5, font_size: 0, panel_size: 0, fit_screen: false, screen_sizes: Default::default(), font: String::new(), suggest_on_open: true, prompt_row: true, combined_tabs: false, ai: true, bg: String::new() }
    }
}

static INODES: std::sync::LazyLock<Mutex<HashMap<String, file_id::FileId>>> = std::sync::LazyLock::new(Default::default);

fn folder_moves(paths: &[String]) -> Vec<(String, Option<String>)> {
    let mut known = INODES.lock().unwrap();
    let mut moves = Vec::new();
    for p in paths {
        if let Some(id) = os::file_key(Path::new(p)) {
            known.insert(p.clone(), id);
            continue;
        }
        let Some(ino) = known.remove(p) else { continue };
        let renamed = Path::new(p).parent().and_then(|dir| std::fs::read_dir(dir).ok()).and_then(|entries| {
            entries.flatten().map(|e| e.path()).find(|e| e.is_dir() && os::file_key(e) == Some(ino))
        });
        let renamed = renamed.map(|r| r.slash());
        if let Some(r) = &renamed {
            known.insert(r.clone(), ino);
        }
        moves.push((p.clone(), renamed));
    }
    moves
}

#[tauri::command]
fn follow_folders(app: AppHandle, paths: Vec<String>) -> Result<Vec<(String, Option<String>)>, String> {
    let moves = folder_moves(&paths);
    if !moves.is_empty() {
        let mut s = read_saved(&app);
        for (old, new) in &moves {
            match (s.folders.iter().position(|p| p == old), new) {
                (Some(i), Some(n)) => s.folders[i] = n.clone(),
                (Some(i), None) => { s.folders.remove(i); }
                _ => {}
            }
        }
        write_saved(&app, &s)?;
    }
    Ok(moves)
}

#[tauri::command]
fn hide_folder(app: AppHandle, path: String) -> Result<(), String> {
    let mut s = read_saved(&app);
    s.folders.retain(|p| *p != path);
    write_saved(&app, &s)
}

#[tauri::command]
fn set_settings(app: AppHandle, settings: Settings) -> Result<(), String> {
    let mut s = read_saved(&app);
    s.settings = settings;
    write_saved(&app, &s)
}

#[tauri::command]
async fn tune(request: String, current: serde_json::Value, themes: Vec<String>, harness: String) -> Result<serde_json::Value, String> {
    if let Some(patch) = intent::settings_words::settings_patch(&request, &current, &themes) {
        return Ok(patch);
    }
    if harness.is_empty() {
        return Err("try words like: bigger text, light theme, a bit see-through, hide the sidebar, turn off suggestions".into());
    }
    let prompt = format!(
        "A terminal app has these settings, with their current values:\n{current}\n\
         Meanings: see_through is how much of the blurred desktop shows through, in percent (0 to 60, a bit is about 15); \
         font_size is in px (0 means the theme default, normal is 13); font is a monospace font name (empty means the theme default); \
         suggest_on_open shows command suggestions when a tab opens; prompt_row draws the project row above the prompt; \
         combined_tabs puts every project's sessions in one tab bar, so ⌘1 to ⌘9 reach any session; \
         theme is one of {themes:?}; folders and log show or hide the side panels; ai turns the AI helper on or off; \
         bg is a background color as #rrggbb, used when they ask for a color (pick a calm shade that keeps text readable).\n\
         The user asks: \"{request}\"\n\
         Reply with only a JSON object holding the keys to change and their new values. No prose."
    );
    let out = tauri::async_runtime::spawn_blocking(move || ask_harness(&harness, &prompt)).await.map_err(|e| e.to_string())??;
    let json = out.find('{').and_then(|a| out.rfind('}').map(|b| &out[a..=b])).ok_or("the model did not return settings")?;
    serde_json::from_str(json).map_err(|e| e.to_string())
}

#[derive(Serialize, Clone)]
struct Pr {
    number: u64,
    url: String,
}

#[derive(Serialize, Default)]
struct Extra {
    pr: Option<Pr>,
    about: Option<String>,
}

fn shown_about(cached: &str, local: String) -> String {
    if cached.is_empty() { local } else { cached.to_string() }
}

fn remember_about(cache: &mut HashMap<String, String>, folder: &str, ai: Result<String, String>, local: String) -> String {
    match ai {
        Ok(reply) => {
            let said = cap_about(&reply, ABOUT_MAX);
            cache.insert(folder.to_string(), said.clone());
            said
        }
        Err(_) => local,
    }
}

fn abouts_path(app: &AppHandle) -> PathBuf {
    saved_path(app).with_file_name("about.json")
}

fn project_text(dir: &Path) -> String {
    let read = |f: &str| std::fs::read_to_string(dir.join(f)).unwrap_or_default();
    let desc = serde_json::from_str::<serde_json::Value>(&read("package.json")).ok().and_then(|v| v["description"].as_str().map(String::from)).unwrap_or_default();
    let readme = notes_files().into_iter().chain(["README.md", "readme.md"]).map(read).find(|s| !s.trim().is_empty()).unwrap_or_default();
    format!("{desc}\n{}", readme.chars().take(1500).collect::<String>()).trim().to_string()
}

// ponytail: PR lookups cached per folder and branch for 5 minutes; one gh call per new branch.
#[tauri::command]
async fn prompt_extra(app: AppHandle, folder: String, branch: String, harness: String) -> Extra {
    static PRS: Mutex<Option<HashMap<String, (u64, Option<Pr>)>>> = Mutex::new(None);
    let key = format!("{folder}\u{1}{branch}");
    let cached = PRS.lock().unwrap().get_or_insert_with(HashMap::new).get(&key).filter(|(at, _)| now() - at < 300_000).map(|(_, p)| p.clone());
    let pr = match cached {
        Some(p) => p,
        None if branch.is_empty() || branch == "main" || branch == "master" => None,
        None => {
            let (f, b) = (folder.clone(), branch.clone());
            let out = tauri::async_runtime::spawn_blocking(move || {
                in_shell(&format!("gh pr view {} --json number,url,state", os::sh_arg(&b))).current_dir(&f).output()
            })
            .await;
            let pr = out.ok().and_then(|o| o.ok()).and_then(|o| serde_json::from_slice::<serde_json::Value>(&o.stdout).ok()).filter(|v| v["state"] == "OPEN").and_then(|v| {
                Some(Pr { number: v["number"].as_u64()?, url: v["url"].as_str()?.to_string() })
            });
            PRS.lock().unwrap().get_or_insert_with(HashMap::new).insert(key, (now(), pr.clone()));
            pr
        }
    };
    let f2 = folder.clone();
    if let Some(about) = tauri::async_runtime::spawn_blocking(move || recent_work(&f2)).await.ok().flatten() {
        return Extra { pr, about: Some(about) };
    }
    let mut abouts: HashMap<String, String> = std::fs::read_to_string(abouts_path(&app)).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
    let about = match abouts.get(&folder) {
        Some(a) => Some(shown_about(&cap_about(a, ABOUT_MAX), describe(Path::new(&folder)))).filter(|a| !a.is_empty()),
        None => {
            let text = project_text(Path::new(&folder));
            let local = describe(Path::new(&folder));
            let ai = if text.len() < 40 {
                Err("too little to go on".to_string())
            } else {
                let prompt = format!("Here is the start of a project's notes:\n{text}\n\nSay what this project is for in 2 to 5 plain lowercase words, at most {ABOUT_MAX} characters, like \"mac-first notes app\". Describe the product, never the framework or starter template. If the notes do not say what the product is, reply with only: none. No period, no quotes, nothing else.");
                tauri::async_runtime::spawn_blocking(move || ask_harness(&harness, &prompt)).await.map_err(|e| e.to_string()).and_then(|r| r)
            };
            let got = remember_about(&mut abouts, &folder, ai, local);
            let _ = std::fs::write(abouts_path(&app), serde_json::to_string(&abouts).unwrap_or_default());
            Some(got).filter(|a| !a.is_empty())
        }
    };
    Extra { pr, about }
}

fn shell_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

fn menu(app: &AppHandle) -> tauri::Result<Menu<tauri::Wry>> {
    let item = |id: &str, text: &str, key: &str| MenuItemBuilder::with_id(id, text).accelerator(key).build(app);
    let app_menu = SubmenuBuilder::new(app, "Rume")
        .about(None)
        .separator()
        .item(&item("settings", "Settings…", "CmdOrCtrl+,")?)
        .separator()
        .services()
        .separator()
        .hide()
        .hide_others()
        .show_all()
        .separator()
        .item(&item("quit", "Quit Rume", "CmdOrCtrl+Q")?)
        .build()?;
    let shell = SubmenuBuilder::new(app, "Shell")
        .item(&item("new_tab", "New Tab", "CmdOrCtrl+T")?)
        .item(&item("browse", "Open Project…", "CmdOrCtrl+O")?)
        .item(&item("open_folder", "Open Folder…", "CmdOrCtrl+Shift+O")?)
        .item(&item("reveal", "Show Folder in Finder", "CmdOrCtrl+Alt+R")?)
        .item(&item("hide_folder", "Remove Folder from Sidebar", "CmdOrCtrl+Alt+Backspace")?)
        .separator()
        .item(&item("close_tab", "Close Tab", "CmdOrCtrl+W")?)
        .separator()
        .item(&item("interrupt", "Send Interrupt", "CmdOrCtrl+.")?)
        .build()?;
    let edit = SubmenuBuilder::new(app, "Edit")
        .undo()
        .redo()
        .separator()
        .cut()
        .copy()
        .paste()
        .item(&item("select_all", "Select All", "CmdOrCtrl+A")?)
        .separator()
        .item(&item("find", "Find…", "CmdOrCtrl+F")?)
        .item(&item("find_sel", "Use Selection for Find", "CmdOrCtrl+E")?)
        .separator()
        .item(&item("keep", "Keep Selection in Log", "CmdOrCtrl+L")?)
        .item(&item("clear", "Clear Scrollback", "CmdOrCtrl+Alt+K")?)
        .build()?;
    let view = SubmenuBuilder::new(app, "View")
        .item(&item("search", "Search Everything…", "CmdOrCtrl+K")?)
        .item(&item("suggest", "Suggest Commands", "CmdOrCtrl+J")?)
        .separator()
        .item(&item("toggle_nav", "Show or Hide Folders", "CmdOrCtrl+B")?)
        .item(&item("toggle_aside", "Show or Hide Log", "CmdOrCtrl+Alt+B")?)
        .separator()
        .item(&item("bigger", "Bigger", "CmdOrCtrl+=")?)
        .item(&item("smaller", "Smaller", "CmdOrCtrl+-")?)
        .item(&item("actual", "Actual Size", "CmdOrCtrl+0")?)
        .separator()
        .item(&item("top", "Scroll to Top", "CmdOrCtrl+Home")?)
        .item(&item("bottom", "Scroll to Bottom", "CmdOrCtrl+End")?)
        .item(&item("page_up", "Page Up", "CmdOrCtrl+PageUp")?)
        .item(&item("page_down", "Page Down", "CmdOrCtrl+PageDown")?)
        .separator()
        .fullscreen()
        .build()?;
    let mut window = SubmenuBuilder::new(app, "Window")
        .minimize()
        .separator()
        .item(&item("next_tab", "Show Next Tab", "CmdOrCtrl+Shift+]")?)
        .item(&item("prev_tab", "Show Previous Tab", "CmdOrCtrl+Shift+[")?)
        .separator();
    for n in 1..=9 {
        window = window.item(&item(&format!("tab_{n}"), &format!("Tab {n}"), &format!("CmdOrCtrl+{n}"))?);
    }
    let window = window
        .separator()
        .item(&item("prev_folder", "Previous Folder", "CmdOrCtrl+Up")?)
        .item(&item("next_folder", "Next Folder", "CmdOrCtrl+Down")?)
        .build()?;
    MenuBuilder::new(app).item(&app_menu).item(&shell).item(&edit).item(&view).item(&window).build()
}

#[tauri::command]
async fn find(app: AppHandle, query: String, extra: Vec<Item>, kind: Option<String>, current: Option<String>) -> Result<Vec<Item>, ()> {
    tauri::async_runtime::spawn_blocking(move || find_now(&app.state::<App>(), query, extra, kind, current)).await.map_err(|_| ())
}

fn find_now(st: &State<App>, query: String, extra: Vec<Item>, kind: Option<String>, current: Option<String>) -> Vec<Item> {
    let code: Vec<Item> = match current.filter(|d| !d.is_empty() && kind.as_deref().is_none_or(|k| k == "file")) {
        Some(dir) => {
            let (root, files) = project_files(&dir);
            rank_files(&files, &query, if kind.is_some() { 30 } else { 5 })
                .into_iter()
                .map(|rel| Item { kind: "file".into(), title: name_of(&rel), sub: rel.clone(), folder: dir.clone(), path: Some(format!("{root}/{rel}")) })
                .collect()
        }
        None => Vec::new(),
    };
    let sessions: Vec<Item> = if kind.as_deref().is_none_or(|k| k == "session") {
        fresh_prompts(st);
        let kept = kept_sessions(st);
        session_hits(&st.prompts.lock().unwrap(), &kept, &query, 5).into_iter().map(|h| {
            let sub = [h.harness.as_str(), &name_of(&h.folder), &h.said].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · ");
            Item { kind: "session".into(), title: h.title.unwrap_or_else(|| h.said.clone()), sub, folder: h.folder, path: Some(h.session) }
        }).collect()
    } else { Vec::new() };
    let rest: Vec<Item> = find_in(st, query, extra, kind).into_iter().filter(|i| i.path.is_none() || !code.iter().any(|c| c.path == i.path)).collect();
    let mut all = code;
    all.extend(sessions);
    all.extend(rest);
    all
}

fn find_in(st: &State<App>, query: String, extra: Vec<Item>, kind: Option<String>) -> Vec<Item> {
    let mut items = extra;
    items.extend(task_items(&st.events.lock().unwrap()));
    if let Some(k) = &kind {
        items.retain(|i| &i.kind == k);
        let q = query.trim().to_lowercase();
        if q.is_empty() {
            return items.into_iter().take(300).collect();
        }
        let mut hits: Vec<Item> = items.iter().filter(|i| i.title.to_lowercase().contains(&q)).cloned().collect();
        hits.sort_by_key(|i| !i.title.to_lowercase().starts_with(&q));
        if !hits.is_empty() {
            return hits.into_iter().take(40).collect();
        }
    }
    search(&items, &query, if kind.is_some() { 40 } else { 12 }).into_iter().cloned().collect()
}


#[derive(Serialize)]
struct SavedSession {
    file: String,
    name: String,
    at: u64,
}

#[tauri::command]
async fn folder_sessions(folder: String) -> Vec<SavedSession> {
    tauri::async_runtime::spawn_blocking(move || {
        registry::saved_in(&home(), &folder, 12).into_iter()
            .filter(|s| !s.name.is_empty())
            .map(|s| SavedSession { file: s.file.slash(), name: s.name, at: s.at })
            .collect()
    })
    .await
    .unwrap_or_default()
}

#[tauri::command]
fn look_up(window: tauri::WebviewWindow, word: String, x: f64, y: f64, font: String, size: f64) -> Result<(), String> {
    os::look_up(&window, word, x, y, font, size)
}

#[tauri::command]
async fn folder_tasks(st: State<'_, App>, folder: String, ai: String) -> Result<Vec<Task>, String> {
    let shells: Vec<(u32, String)> = st.sessions.lock().unwrap().iter()
        .filter(|(_, s)| s.folder == folder)
        .filter_map(|(id, s)| Some((s.child.process_id()?, id.clone())))
        .collect();
    if shells.is_empty() {
        return Ok(Vec::new());
    }
    tauri::async_runtime::spawn_blocking(move || {
        let procs = procs();
        let (mut pids, mut stack): (Vec<u32>, Vec<u32>) = (Vec::new(), shells.iter().map(|s| s.0).collect());
        while let Some(p) = stack.pop() {
            for c in procs.iter().filter(|c| c.ppid == p) {
                pids.push(c.pid);
                stack.push(c.pid);
            }
        }
        if pids.is_empty() {
            return Vec::new();
        }
        let list = pids.iter().map(|p| p.to_string()).collect::<Vec<_>>().join(",");
        let files = parse_lsof_files(&stdout(&["lsof", "-a", "-p", &list, "-d", "1", "-Fptn"]));
        let ports: HashMap<u32, Vec<u16>> = os::listening().into_iter().filter(|(p, _)| pids.contains(p)).collect();
        let mut tasks = find_tasks(&procs, &shells, &files, &ports);
        for t in &mut tasks {
            t.name = agents::tabs::run_label(&t.cmd, t.secs, &ai, &folder);
        }
        tasks
    })
    .await
    .map_err(|e| e.to_string())
}

#[derive(Serialize)]
struct Platform {
    win: bool,
    pc: bool,
    home: String,
    machine: &'static str,
    files: &'static str,
    shell: String,
    keys: HashMap<String, String>,
    controls: bool,
    git_help: (&'static str, &'static str),
}

#[tauri::command]
fn platform() -> Platform {
    let keys = os::keys().into_iter().map(|(id, _, accel)| (id, accel)).collect();
    Platform { win: os::WINDOWS, pc: os::PC, home: home().slash(), machine: os::MACHINE, files: os::FILES, shell: shell_name(), keys, controls: os::OWN_CONTROLS, git_help: os::GIT_HELP }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let builder = tauri::Builder::default();
    // a second launch shows the open window: two copies would each save their own folder list over the other's.
    // The Mac already brings the running app forward, and a preview opened with `open -n` must still start.
    #[cfg(not(target_os = "macos"))]
    let builder = builder.plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
        if let Some(w) = app.get_webview_window("main") {
            let _ = w.unminimize();
            let _ = w.show();
            let _ = w.set_focus();
        }
    }));
    let builder = builder
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_window_state::Builder::default().with_state_flags(tauri_plugin_window_state::StateFlags::all() & !tauri_plugin_window_state::StateFlags::DECORATIONS).build())
        .manage(App::default())
        .setup(|app| {
            if let Ok(dir) = app.path().app_data_dir() {
                if let Some(parent) = dir.parent() {
                    move_old_data(&parent.join("net.webmatrices.burrow"), &dir);
                }
            }
            // the Mac reaches other disks through /Volumes; Windows names each drive, so each one is allowed
            if os::WINDOWS {
                for d in b'A'..=b'Z' {
                    let root = format!("{}:/", d as char);
                    if std::path::Path::new(&root).is_dir() {
                        let _ = app.asset_protocol_scope().allow_directory(&root, true);
                    }
                }
            }
            os::main_window(app)?;
            Ok(())
        });
    let builder = if os::MENU_BAR { builder.menu(menu) } else { builder };
    builder
        .on_menu_event(|app, e| {
            let _ = app.emit("menu", e.id().as_ref());
        })
        .invoke_handler(tauri::generate_handler![platform, load, save_log, save_image, copy_image, dropped_paths, palette_home, clone_repo, command_for, intent::commands::understand, intent::commands::is_action, follow_folders, agents::asking::quick_question, agents::tabs::carry_chat, agents::tabs::agent_in_tab, agents::tabs::tab_names, agents::tabs::tab_busy, agents::tabs::copy_last_block, agents::tabs::copy_text, agents::tabs::paste_text, agents::tabs::session_assets, resume_for, look_up, intent::commands::teach, run_command, stop_run, history, history_opened, running_commands, agents::asking::ready_harness, git_ready, install_git, projects, themes::commands::themes, themes::commands::theme_css, themes::commands::set_theme, themes::commands::copy_theme, themes::commands::install_theme, themes::commands::tint, themes::commands::colors, quit_now, kept_page, intent::commands::phrases, answer_here, add_folder, index, statements, suggest_now, set_settings, tune, prompt_extra, hide_folder, pty::pty_open, pty::pty_write, pty::pty_parsed, pty::pty_resize, pty::pty_close, pty::move_tab, find, agents::asking::ask,folder_sessions, folder_tasks, files::read_log, files::open_file, files::peek, files::is_folder, files::read_file, files::write_file, files::file_diff])
        .build(tauri::generate_context!())
        .expect("error while running Rume")
        .run(|_, e| if matches!(e, tauri::RunEvent::ExitRequested { .. } | tauri::RunEvent::Exit) {
            pty::QUITTING.store(true, std::sync::atomic::Ordering::Relaxed);
        });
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
    use crate::agents::asking::{answer_args, answers, qq_prompt, Tab};
    use crate::files::diff_of;

    #[test]
    fn the_page_handed_over_at_quit_comes_back_once() {
        let d = tempfile::tempdir().unwrap();
        let file = d.path().join("page.json");
        stash(&file, r#"{"rume-screen-/p":"hello"}"#);
        assert_eq!(unstash(&file).as_deref(), Some(r#"{"rume-screen-/p":"hello"}"#));
        assert_eq!(unstash(&file), None);
    }

    #[test]
    fn quick_questions_can_look_things_up_but_never_change_anything() {
        let args = answer_args("claude");
        let claude = args.join(" ");
        let tools = claude.split("--tools ").nth(1).unwrap().split(' ').next().unwrap();
        for bad in ["Edit", "Write", "NotebookEdit", "Task"] {
            assert!(!tools.contains(bad), "{bad} in {tools}");
        }
        let allowed = args.iter().skip_while(|a| **a != "--allowedTools").nth(1).unwrap();
        assert!(allowed.contains("Bash(git worktree list:*)") && allowed.contains("Bash(gh pr list:*)"), "{allowed}");
        for broad in ["Bash(git:*)", "Bash(gh:*)", "Bash(*)", "Bash(git branch:*)", "Bash(git tag:*)", "Bash(git remote:*)", "Bash(git worktree:*)"] {
            assert!(!allowed.split(',').any(|a| a == broad), "{broad} would let a quick question change things");
        }
        assert!(claude.starts_with("-p "));
        let codex = answer_args("codex");
        assert_eq!(codex.first(), Some(&"exec"));
        assert_eq!(codex.last(), Some(&"-"));
        assert!(codex.windows(2).any(|w| w == ["--sandbox", "read-only"]));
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
        st.events.lock().unwrap().push(Event { at: 100, folder: "/p/alpha".into(), cmd: Some("codex resume t0".into()) });
        assert_eq!(folder_key(&st, home.path(), "/p/alpha"), 9000);
        assert_eq!(folder_key(&st, home.path(), "/p/beta"), 0);
    }

    #[test]
    fn quick_questions_carry_the_moment_and_the_plain_style() {
        let tab = Tab { agent: "claude".into(), asked: vec!["port the app to windows".into()], screen: "$ python train.py\nepoch 3/10 loss 0.41".into() };
        let p = qq_prompt("what is this run doing", "beta-tool", "branch main, 2 files changed", &["bun run tauri build".into()], &["fix the tooltip".into()], "claude in tab 2", &tab);
        for part in ["what is this run doing", "beta-tool","branch main, 2 files changed", "bun run tauri build", "fix the tooltip", "claude in tab 2",
            "port the app to windows", "epoch 3/10 loss 0.41", "this session", "this work"] {
            assert!(p.contains(part), "{part}");
        }
        assert!(p.find("epoch 3/10").unwrap() < p.find("branch main").unwrap(), "the active tab comes before the folder");
        assert!(p.contains("plain English") && p.contains("two to four"));
        let bare = qq_prompt("what is a mutex", "~", "", &[], &[], "", &Tab::default());
        assert!(!bare.contains("Recent commands") && !bare.contains("Last prompts") && !bare.contains("On its screen"));
    }

    #[test]
    fn folders_that_move_or_vanish_are_noticed() {
        let d = std::env::temp_dir().join(format!("rume-moves-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        for n in ["a", "b", "c"] {
            std::fs::create_dir_all(d.join(n)).unwrap();
        }
        let s = |n: &str| d.join(n).slash();
        let all = vec![s("a"), s("b"), s("c")];
        assert!(folder_moves(&all).is_empty());
        std::fs::rename(d.join("a"), d.join("a2")).unwrap();
        std::fs::remove_dir_all(d.join("b")).unwrap();
        let mut moves = folder_moves(&all);
        moves.sort();
        assert_eq!(moves, vec![(s("a"), Some(s("a2"))), (s("b"), None)]);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_subfolder_searches_its_whole_repo() {
        let repo = std::env::temp_dir().join(format!("rume-sub-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&repo);
        std::fs::create_dir_all(repo.join("src/routes")).unwrap();
        std::fs::create_dir_all(repo.join("backend")).unwrap();
        assert!(std::process::Command::new("git").args(["init", "-q"]).current_dir(&repo).status().unwrap().success());
        std::fs::write(repo.join("src/routes/page.svelte"), "x").unwrap();
        std::fs::write(repo.join("backend/main.rs"), "x").unwrap();
        let (root, files) = project_files(&repo.join("backend").to_string_lossy());
        let root = std::fs::canonicalize(root).unwrap();
        assert_eq!(root, std::fs::canonicalize(&repo).unwrap());
        assert!(files.iter().any(|(f, _)| f == "src/routes/page.svelte"));
        assert!(files.iter().any(|(f, _)| f == "backend/main.rs"));
        let plain = std::env::temp_dir().join(format!("rume-plain-{}", std::process::id()));
        std::fs::create_dir_all(&plain).unwrap();
        assert!(project_files(&plain.to_string_lossy()).1.is_empty());
        let _ = std::fs::remove_dir_all(&repo);
        let _ = std::fs::remove_dir_all(&plain);
    }

    #[test]
    fn diffs_show_edits_new_files_and_nothing_outside_git() {
        let d = std::env::temp_dir().join(format!("rume-diff-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("repo")).unwrap();
        std::fs::create_dir_all(d.join("plain")).unwrap();
        let repo = d.join("repo");
        let git = |args: &[&str]| assert!(os::command("git").args(args).current_dir(&repo).output().unwrap().status.success());
        git(&["init", "-q"]);
        std::fs::write(repo.join("a.txt"), "one\ntwo\n").unwrap();
        std::fs::write(repo.join("same.txt"), "same\n").unwrap();
        git(&["add", "."]);
        git(&["-c", "user.name=t", "-c", "user.email=t@t", "commit", "-qm", "x"]);
        std::fs::write(repo.join("a.txt"), "one\nthree\n").unwrap();
        std::fs::write(repo.join("new.txt"), "fresh\n").unwrap();
        std::fs::write(d.join("plain/b.txt"), "b\n").unwrap();
        let s = |p: PathBuf| p.slash();

        let edit = diff_of(&s(repo.join("a.txt"))).unwrap();
        assert!(edit.contains("-two") && edit.contains("+three"), "{edit}");
        assert!(diff_of(&s(repo.join("new.txt"))).unwrap().contains("+fresh"));
        assert_eq!(diff_of(&s(repo.join("same.txt"))).unwrap(), "");
        assert_eq!(diff_of(&s(d.join("plain/b.txt"))), None);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    #[cfg(unix)] // runs the zsh hook
    fn shell_hook_reads_branch_without_git() {
        let d = std::env::temp_dir().join(format!("rume-hook-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("repo/.git")).unwrap();
        std::fs::create_dir_all(d.join("repo/src/deep")).unwrap();
        std::fs::write(d.join("repo/.git/HEAD"), "ref: refs/heads/feat/search\n").unwrap();
        std::fs::create_dir_all(d.join("detached/.git")).unwrap();
        std::fs::write(d.join("detached/.git/HEAD"), "3f2a9c1d00aa\n").unwrap();
        std::fs::write(d.join("rume.sh"), include_str!("../shell/rume.sh")).unwrap();
        for sh in ["/bin/zsh", "/bin/bash"] {
            let run = |dir: &str| {
                let out = os::command(sh).args(["-c", &format!("HOME={0}; . {0}/rume.sh; cd {0}/{dir}; _rume_branch", d.display())])
                    .env("PATH", "/nonexistent").output().unwrap();
                String::from_utf8_lossy(&out.stdout).trim().to_string()
            };
            assert_eq!(run("repo/src/deep"), "feat/search", "{sh}");
            assert_eq!(run("detached"), "3f2a9c1", "{sh}");
            assert_eq!(run(""), "", "{sh}");
        }
    }

    #[test]
    fn empty_cached_description_falls_back_to_local() {
        assert_eq!(shown_about("", "a budget tracker".into()), "a budget tracker");
        assert_eq!(shown_about("mac-first notes app", "a budget tracker".into()), "mac-first notes app");
    }

    #[test]
    fn failed_ai_description_is_not_cached() {
        let mut cache = HashMap::new();
        assert_eq!(remember_about(&mut cache, "/p/alpha", Err("claude is not installed".into()), "a budget tracker".into()), "a budget tracker");
        assert!(cache.is_empty());
        assert_eq!(remember_about(&mut cache, "/p/beta", Ok("none".into()), "a log viewer".into()), "");
        assert_eq!(cache.get("/p/beta").map(String::as_str), Some(""));
        assert_eq!(remember_about(&mut cache, "/p/gamma", Ok("Mac-first notes app.".into()), String::new()), "mac-first notes app");
        assert_eq!(cache.get("/p/gamma").map(String::as_str), Some("mac-first notes app"));
    }

    #[test]
    #[cfg(unix)] // fakes an agent with a shell script
    fn a_harness_counts_only_when_it_answers_in_time() {
        let t = std::time::Duration::from_secs(2);
        assert!(answers(Path::new("/bin/cat"), &[], "ok", t));
        assert!(!answers(Path::new("/usr/bin/false"), &[], "ok", t));
        assert!(!answers(Path::new("/usr/bin/true"), &[], "ok", t));
        assert!(!answers(Path::new("/bin/sleep"), &["5"], "ok", t));
        assert!(!answers(Path::new("/no/such/bin"), &[], "ok", t));
    }

    #[test]
    fn folder_context_shows_uncommitted_work_and_files() {
        let d = tempfile::tempdir().unwrap();
        let git = |args: &[&str]| { os::command("git").args(args).current_dir(d.path()).output().unwrap(); };
        git(&["init", "-q", "-b", "main"]);
        git(&["remote", "add", "origin", "https://code.acme.test/acme/alpha.git"]);
        git(&["remote", "add", "mirror", "https://sam:secret123@git.example.com/alpha.git"]);
        std::fs::write(d.path().join("notes.txt"), "first line\n").unwrap();
        let ctx = folder_context(d.path());
        assert!(ctx.contains("origin https://code.acme.test/acme/alpha.git"), "{ctx}");
        assert!(ctx.contains("mirror https://***@git.example.com/alpha.git"), "{ctx}");
        assert!(!ctx.contains("secret123"), "{ctx}");
        assert!(ctx.contains("main"), "{ctx}");
        assert!(ctx.contains("?? notes.txt"), "{ctx}");
        assert!(ctx.contains("files: notes.txt"), "{ctx}");
        let plain = tempfile::tempdir().unwrap();
        std::fs::write(plain.path().join("a.md"), "x").unwrap();
        assert_eq!(folder_context(plain.path()), "files: a.md");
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
