mod answer;
mod core;
mod harness;
mod intent;

use core::{cap_about, live_line, describe, find_moved, relink_lines,nearest_dir, pick_git, project_count, project_id, project_tools, fact_line,git_brief, peek_text, theme_from, ABOUT_MAX,category, path_slug, feed_input, find_icon, is_asset, is_ignored, is_root, kind_of, move_old_data, name_of, task_items, find_bin, short_error, find_tasks, parse_lsof_files, parse_lsof_ports, parse_ps, Task, all_projects, common_roots, parse_history, parse_shell_history, project_hints, replay, printed_paths, first_folders, bare_command, named_folder, needs_ok, repo_in, run_key, search, shared_parents, suggest, usual_folders, Child, Event, Item, Prompt};
use notify::{EventKind, RecursiveMode, Watcher};
use portable_pty::{native_pty_system, CommandBuilder, MasterPty, PtySize};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::io::{Read, Write};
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
}

fn folder_of(id: &str) -> &str {
    id.split('\u{1}').next().unwrap_or(id)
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
    titles: Mutex<HashMap<PathBuf, (std::time::SystemTime, core::Kept)>>,
    history_at: Mutex<Vec<Option<std::time::SystemTime>>>,
}

fn history_files() -> Vec<PathBuf> {
    let h = home();
    harness::ALL.iter().filter_map(|x| Some(x.root(&h).join(x.history?))).filter(|p| p.is_file()).collect()
}

fn read_histories() -> (Vec<core::RecentFolder>, Vec<Prompt>, Vec<Option<std::time::SystemTime>>) {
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

fn kept_sessions(st: &App) -> HashMap<String, core::Kept> {
    let h = home();
    let mut cache = st.titles.lock().unwrap();
    harness::with_sessions(&h).flat_map(|x| x.kept(&h, &mut cache)).collect()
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
    let agent = harness::named(&kept.harness).ok_or("unknown agent")?;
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

const BUILT_IN: &[(&str, &str)] = &[
    ("system.css", include_str!("../themes/system.css")),
    ("paper.css", include_str!("../themes/paper.css")),
    ("night.css", include_str!("../themes/night.css")),
    ("focus.css", include_str!("../themes/focus.css")),
];

const GUIDE: &str = include_str!("../themes/GUIDE.md");

fn notes_files() -> Vec<&'static str> {
    std::iter::once("AGENTS.md").chain(harness::notes_files()).collect()
}

#[derive(Serialize)]
struct Themes {
    dir: String,
    list: Vec<String>,
    current: String,
}

fn themes_dir(app: &AppHandle) -> PathBuf {
    let dir = saved_path(app).with_file_name("themes");
    let _ = std::fs::create_dir_all(&dir);
    for (name, body) in BUILT_IN.iter().copied().chain(notes_files().into_iter().map(|n| (n, GUIDE))) {
        let p = dir.join(name);
        if std::fs::read_to_string(&p).ok().as_deref() != Some(body) {
            let _ = std::fs::write(p, body);
        }
    }
    dir
}

fn theme_file(app: &AppHandle, name: &str) -> Result<PathBuf, String> {
    let clean: String = name.chars().filter(|c| c.is_alphanumeric() || *c == '-' || *c == '_').collect();
    if clean.is_empty() {
        return Err("a theme needs a name".into());
    }
    Ok(themes_dir(app).join(format!("{clean}.css")))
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
    std::fs::read_to_string(saved_path(app)).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}

fn write_saved(app: &AppHandle, s: &Saved) -> Result<(), String> {
    std::fs::write(saved_path(app), serde_json::to_string_pretty(s).map_err(|e| e.to_string())?).map_err(|e| e.to_string())
}

fn shell() -> String {
    std::env::var("SHELL").unwrap_or_else(|_| "/bin/zsh".into())
}

fn bin_dirs() -> Vec<PathBuf> {
    let h = home();
    let mut dirs: Vec<PathBuf> = [".local/bin", ".bun/bin", ".npm-global/bin", ".cargo/bin"].iter().map(|p| h.join(p)).collect();
    dirs.extend(harness::bin_dirs(&h));
    dirs.extend(["/opt/homebrew/bin", "/usr/local/bin", "/usr/bin", "/bin"].map(PathBuf::from));
    dirs.extend(std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()));
    dirs
}

// ponytail: the first installed agent that can answer, in registry order; true "last used" needs per-session tracking of which agent ran.
fn harness() -> String {
    harness::first_installed_that_answers(&bin_dirs()).map_or("zsh", |h| h.bin).to_string()
}

fn harness_args(h: &str) -> Vec<&'static str> {
    harness::named(h).map(|x| x.ask.to_vec()).unwrap_or_default()
}

fn answer_args(h: &str) -> Vec<&'static str> {
    harness::named(h).map(|x| x.answer.to_vec()).unwrap_or_default()
}

fn answering() -> impl Iterator<Item = &'static harness::Harness> {
    harness::ALL.iter().filter(|h| !h.ask.is_empty())
}

fn answers(bin: &Path, args: &[&str], prompt: &str, limit: std::time::Duration) -> bool {
    let Ok(mut child) = std::process::Command::new(bin).args(args)
        .env("PATH", std::env::join_paths(bin_dirs()).unwrap_or_default())
        .stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::null())
        .spawn() else { return false };
    if let Some(mut i) = child.stdin.take() {
        let _ = i.write_all(prompt.as_bytes());
    }
    let start = std::time::Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(s)) => {
                let mut out = String::new();
                let _ = child.stdout.take().map(|mut o| std::io::Read::read_to_string(&mut o, &mut out));
                return s.success() && !out.trim().is_empty();
            }
            Ok(None) if start.elapsed() < limit => std::thread::sleep(std::time::Duration::from_millis(100)),
            _ => { let _ = child.kill(); return false; }
        }
    }
}

#[tauri::command]
async fn ready_harness(st: State<'_, App>) -> Result<Option<String>, ()> {
    if let Some(r) = st.ready.lock().unwrap().clone() {
        return Ok(r);
    }
    let found = tauri::async_runtime::spawn_blocking(|| {
        let dirs = bin_dirs();
        answering().find(|h| find_bin(h.bin, &dirs).is_some_and(|b| answers(&b, h.ask, "Reply with the single word: ok", std::time::Duration::from_secs(40)))).map(|h| h.bin.to_string())
    }).await.unwrap_or(None);
    *st.ready.lock().unwrap() = Some(found.clone());
    Ok(found)
}

fn run_harness(h: &str, prompt: &str, args: &[&str]) -> Result<String, String> {
    let dirs = bin_dirs();
    let bin = find_bin(h, &dirs).ok_or_else(|| format!("{h} is not installed"))?;
    let mut child = std::process::Command::new(bin)
        .args(args)
        .env("PATH", std::env::join_paths(&dirs).unwrap_or_default())
        .current_dir(home())
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .map_err(|e| short_error(h, &e.to_string()))?;
    child.stdin.take().ok_or("no stdin")?.write_all(prompt.as_bytes()).map_err(|e| e.to_string())?;
    let out = child.wait_with_output().map_err(|e| short_error(h, &e.to_string()))?;
    if !out.status.success() {
        return Err(short_error(h, &String::from_utf8_lossy(&out.stderr)));
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

fn ask_with(h: &str, prompt: &str, args_for: fn(&str) -> Vec<&'static str>) -> Result<String, String> {
    run_harness(h, prompt, &args_for(h)).or_else(|first| {
        answering().filter(|o| o.bin != h).find_map(|o| run_harness(o.bin, prompt, &args_for(o.bin)).ok()).ok_or(first)
    })
}

fn ask_harness(h: &str, prompt: &str) -> Result<String, String> {
    ask_with(h, prompt, harness_args)
}

fn ask_only(h: &str, prompt: &str) -> Result<String, String> {
    ask_with(h, prompt, answer_args)
}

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
    let hs = h.to_string_lossy().into_owned();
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
                    let new = new.to_string_lossy().into_owned();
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
    let mut folders = vec![Folder { root: true, name: "~".into(), ..Folder::new(&hs, String::new(), 0, "zsh") }];
    let own = saved_path(&app).parent().map(|d| d.to_string_lossy().into_owned()).unwrap_or_default();
    let shown = |p: &String| !saved.hidden.contains(p) && (own.is_empty() || !p.starts_with(&own));
    folders.extend(saved.roots.iter().filter(|p| **p != hs && shown(p)).map(|p| Folder { root: true, ..Folder::new(p, String::new(), 0, "zsh") }));
    folders.extend(saved.folders.iter().filter(|p| shown(p) && !folders.iter().any(|f| &f.path == *p)).map(|p| Folder { missing: !Path::new(p).is_dir(), ..Folder::new(p, String::new(), now(), "zsh") }).collect::<Vec<_>>());
    for r in recent.into_iter().filter(|r| shown(&r.path) && Path::new(&r.path).is_dir()).take(30) {
        if let Some(f) = folders.iter_mut().find(|f| f.path == r.path) {
            if f.at < r.at {
                (f.last, f.at) = (r.last, r.at);
            }
            continue;
        }
        let root = !saved.not_roots.contains(&r.path) && is_root(Path::new(&r.path), &h);
        folders.push(Folder { root, ..Folder::new(&r.path, r.last, r.at, if root { "zsh" } else { &agent }) });
    }
    let projects: Vec<&str> = folders.iter().filter(|f| !f.root && !f.missing).map(|f| f.path.as_str()).collect();
    let usual = common_roots(&h).into_iter().map(|p| p.to_string_lossy().into_owned());
    let mut seen = std::collections::HashSet::new();
    let mut found: Vec<String> = shared_parents(&projects).into_iter().chain(usual)
        .filter(|p| seen.insert(p.to_lowercase()) && *p != hs && shown(p) && !saved.not_roots.contains(p) && !folders.iter().any(|f| f.path == *p) && is_root(Path::new(p), &h))
        .collect();
    found.sort_by_cached_key(|p| std::cmp::Reverse(project_count(Path::new(p))));
    let at = folders.iter().take_while(|f| f.root).count();
    for (i, p) in found.iter().enumerate() {
        folders.insert(at + i, Folder { root: true, ..Folder::new(p, String::new(), 0, "zsh") });
    }
    let said = read_said(&app);
    for f in folders.iter_mut().filter(|f| !f.root) {
        f.icon = find_icon(Path::new(&f.path)).map(|p| p.to_string_lossy().into());
        f.category = category(Path::new(&f.path)).into();
        f.said = said.get(&f.path).map(|s| s.text.clone());
        f.pinned = saved.folders.contains(&f.path);
    }
    Loaded { folders, log: saved.log, harness: harness(), indexed: saved.indexed, settings: saved.settings, moved }
}

fn folder_key(st: &App, folder: &str) -> u64 {
    let p = st.prompts.lock().unwrap().iter().filter(|p| p.folder == folder).map(|p| p.at).max().unwrap_or(0);
    let e = st.events.lock().unwrap().iter().filter(|e| e.folder == folder && e.cmd.is_some()).map(|e| e.at).max().unwrap_or(0);
    p.max(e)
}

// ponytail: one haiku call per folder whose work changed since its last statement, oldest work never re-sent.
#[tauri::command]
async fn statements(app: AppHandle, folders: Vec<String>, harness: String) -> Result<(), String> {
    let mut cache = read_said(&app);
    for folder in folders {
        let st = app.state::<App>();
        let key = folder_key(&st, &folder);
        if cache.get(&folder).is_some_and(|s| s.key == key && key != 0) {
            continue;
        }
        let facts = {
            let last = st.events.lock().unwrap().iter().rev().find(|e| e.folder == folder && e.cmd.is_some()).map(|e| (e.cmd.clone().unwrap_or_default(), e.at));
            let f = folder.clone();
            let git = tauri::async_runtime::spawn_blocking(move || {
                std::process::Command::new(git()?).args(["--no-optional-locks", "-C", &f, "status", "--porcelain", "--branch"]).output().ok()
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
    let lines: Vec<String> = prompts.into_iter().rev().chain(cmds.into_iter().rev()).collect();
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
    let sh = name_of(&shell());
    let files: Vec<PathBuf> = [".zsh_history", ".bash_history", ".local/share/fish/fish_history"].iter().map(|f| h.join(f)).filter(|p| p.is_file()).collect();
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
        let more: Vec<String> = first_folders(&st.events.lock().unwrap(), &h, 3 + s.folders.len())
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
    let folder = folder_of(&id);
    let prev = st.last_cmd.lock().unwrap().get(folder).cloned();
    picks_for(&st, folder, prev.as_deref())
}

#[tauri::command]
fn save_image(app: AppHandle, bytes: Vec<u8>, ext: String) -> Result<String, String> {
    let ext: String = ext.chars().filter(|c| c.is_ascii_alphanumeric()).take(5).collect();
    let dir = saved_path(&app).with_file_name("images");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let path = dir.join(format!("{}.{}", now(), if ext.is_empty() { "png" } else { &ext }));
    std::fs::write(&path, bytes).map_err(|e| e.to_string())?;
    Ok(path.to_string_lossy().into_owned())
}

#[tauri::command]
fn copy_image(path: String) -> Result<(), String> {
    const SCRIPT: &str = r#"use framework "AppKit"
on run argv
  set img to current application's NSImage's alloc()'s initWithContentsOfFile:(item 1 of argv)
  if img is missing value then error "not an image"
  set pb to current application's NSPasteboard's generalPasteboard()
  pb's clearContents()
  pb's writeObjects:{img}
end run"#;
    let out = std::process::Command::new("/usr/bin/osascript").args(["-e", SCRIPT, &path]).output().map_err(|e| e.to_string())?;
    if out.status.success() { Ok(()) } else { Err(String::from_utf8_lossy(&out.stderr).into_owned()) }
}

#[tauri::command]
fn save_log(app: AppHandle, log: Vec<Entry>) -> Result<(), String> {
    let mut s = read_saved(&app);
    s.log = log;
    write_saved(&app, &s)
}

#[tauri::command]
fn themes(app: AppHandle, st: State<App>) -> Result<Themes, String> {
    let dir = themes_dir(&app);
    let mut list: Vec<String> = std::fs::read_dir(&dir)
        .map_err(|e| e.to_string())?
        .flatten()
        .filter_map(|e| e.file_name().to_str()?.strip_suffix(".css").map(String::from))
        .collect();
    list.sort();
    if let Some(i) = list.iter().position(|n| n == "system") {
        let s = list.remove(i);
        list.insert(0, s);
    }
    let mut ws = st.watchers.lock().unwrap();
    if !ws.contains_key("\0themes") {
        let app2 = app.clone();
        let mut w = notify::recommended_watcher(move |res: notify::Result<notify::Event>| {
            let Ok(ev) = res else { return };
            for p in ev.paths.iter().filter(|p| p.extension().is_some_and(|e| e == "css")) {
                let _ = app2.emit("theme-file", p.file_stem().map(|s| s.to_string_lossy().into_owned()));
            }
        })
        .map_err(|e| e.to_string())?;
        w.watch(&dir, RecursiveMode::NonRecursive).map_err(|e| e.to_string())?;
        ws.insert("\0themes".into(), w);
    }
    let current = read_saved(&app).theme;
    let current = if list.contains(&current) { current } else { "system".into() };
    Ok(Themes { dir: dir.to_string_lossy().into(), list, current })
}

#[tauri::command]
fn theme_css(app: AppHandle, name: String) -> String {
    theme_file(&app, &name).ok().and_then(|p| std::fs::read_to_string(p).ok()).unwrap_or_default()
}

#[tauri::command]
fn set_theme(app: AppHandle, name: String) -> Result<(), String> {
    let mut s = read_saved(&app);
    s.theme = name;
    write_saved(&app, &s)
}

#[tauri::command]
fn copy_theme(app: AppHandle, from: String, name: String) -> Result<String, String> {
    let to = theme_file(&app, &name)?;
    if to.exists() {
        return Err(format!("{name} already exists"));
    }
    let body = std::fs::read_to_string(theme_file(&app, &from)?).unwrap_or_default();
    std::fs::write(&to, format!("/* {name}, started from {from}. */\n{body}")).map_err(|e| e.to_string())?;
    Ok(to.file_stem().unwrap_or_default().to_string_lossy().into())
}

static QUESTIONS: std::sync::OnceLock<intent::Matcher> = std::sync::OnceLock::new();

fn pasted_images(folders: &[String]) -> Vec<(String, u64, String)> {
    let prefixes: Vec<&str> = harness::ALL.iter().filter_map(|h| h.images).collect();
    let mut roots = vec![PathBuf::from("/private/tmp"), std::env::temp_dir()];
    roots.dedup();
    let dirs = roots.iter().flat_map(|r| std::fs::read_dir(r).into_iter().flatten().flatten())
        .filter(|e| prefixes.iter().any(|p| e.file_name().to_string_lossy().starts_with(p)))
        .flat_map(|e| std::fs::read_dir(e.path()).into_iter().flatten().flatten());
    let mut out = Vec::new();
    for project in dirs {
        let dir_name = project.file_name().to_string_lossy().into_owned();
        let folder = folders.iter().find(|f| path_slug(f) == dir_name).cloned().unwrap_or_default();
        for session in std::fs::read_dir(project.path()).into_iter().flatten().flatten() {
            for img in std::fs::read_dir(session.path().join("images")).into_iter().flatten().flatten() {
                let at = img.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_millis() as u64);
                out.push((img.path().to_string_lossy().into_owned(), at, folder.clone()));
            }
        }
    }
    out
}

#[tauri::command]
async fn answer_here(app: AppHandle, query: String, folder: String, today: u64, made: Vec<(String, u64, String)>) -> Option<answer::Answer> {
    let st = app.state::<App>();
    let (events, prompts) = (st.events.lock().unwrap().clone(), st.prompts.lock().unwrap().clone());
    tauri::async_runtime::spawn_blocking(move || {
        let mut folders: Vec<String> = events.iter().map(|e| e.folder.clone()).chain(prompts.iter().map(|p| p.folder.clone())).collect();
        folders.sort();
        folders.dedup();
        let images = pasted_images(&folders);
        let k = answer::Known { now: now(), today, here: or_home(folder), folders, events, prompts, images, made };
        answer::answer(QUESTIONS.get_or_init(answer::questions), &query, &k)
    })
    .await
    .ok()
    .flatten()
}

#[tauri::command]
fn phrases(app: AppHandle, scope: String) -> Vec<String> {
    match scope.as_str() {
        "settings" => intent::SETTINGS_SAYS.iter().map(|s| s.to_string()).collect(),
        "command" => matcher(&app).lock().unwrap().phrases().into_iter().map(|(_, s)| s).collect(),
        _ => Vec::new(),
    }
}

#[tauri::command]
fn quit_now(app: AppHandle) {
    app.exit(0);
}

#[tauri::command]
fn colors() -> Vec<(String, String, String)> {
    intent::COLORS.iter().filter(|(n, _, _)| *n != "grey").map(|(n, d, l)| (n.to_string(), d.to_string(), l.to_string())).collect()
}

#[tauri::command]
fn tint(app: AppHandle, bg: String) -> Result<String, String> {
    let h = bg.trim_start_matches('#');
    let full: String = if h.len() == 3 { h.chars().flat_map(|c| [c, c]).collect() } else { h.to_string() };
    let ch = |i: usize| u8::from_str_radix(full.get(i..i + 2).unwrap_or("00"), 16).unwrap_or(0) as f64;
    let dark = (0.2126 * ch(0) + 0.7152 * ch(2) + 0.0722 * ch(4)) / 255.0 < 0.5;
    let fg = if dark { "#e6e8eb" } else { "#1d1d1f" };
    let css = theme_from("tint", &format!("background = #{full}\nforeground = {fg}\n")).ok_or("not a color Rume can use")?;
    std::fs::write(theme_file(&app, "tint")?, css).map_err(|e| e.to_string())?;
    Ok("tint".into())
}

#[tauri::command]
fn install_theme(app: AppHandle, path: String) -> Result<String, String> {
    let from = Path::new(&path);
    let stem = from.file_stem().and_then(|s| s.to_str()).ok_or("not a file")?;
    let to = theme_file(&app, stem)?;
    if from.extension().is_some_and(|e| e.eq_ignore_ascii_case("css")) {
        std::fs::copy(from, &to).map_err(|e| e.to_string())?;
    } else {
        let text = std::fs::read_to_string(from).map_err(|e| e.to_string())?;
        let css = theme_from(stem, &text).ok_or("not a theme Rume can read")?;
        std::fs::write(&to, css).map_err(|e| e.to_string())?;
    }
    Ok(to.file_stem().unwrap_or_default().to_string_lossy().into())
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
        return Ok(Some(path.to_string_lossy().into_owned()));
    }
    let bin = git().ok_or(NO_GIT)?;
    let (r, n) = (root.clone(), name.clone());
    let out = tauri::async_runtime::spawn_blocking(move || {
        std::process::Command::new(bin).args(["clone", &url, &n]).current_dir(&r).output()
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| e.to_string())?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        return Err(err.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("git clone failed").trim().to_string());
    }
    Ok(Some(path.to_string_lossy().into_owned()))
}

const NO_GIT: &str = "git isn't on this Mac";

fn git() -> Option<PathBuf> {
    pick_git(|p| p.is_file())
}

#[tauri::command]
fn git_ready() -> bool {
    git().is_some()
}

#[tauri::command]
fn install_git() -> Result<(), String> {
    std::process::Command::new("/usr/bin/xcode-select").arg("--install").status().map_err(|e| e.to_string())?;
    std::thread::spawn(|| {
        for _ in 0..20 {
            std::thread::sleep(std::time::Duration::from_millis(250));
            let up = std::process::Command::new("pgrep").args(["-f", "Install Command Line Developer Tools"]).output().is_ok_and(|o| o.status.success());
            if up {
                let _ = std::process::Command::new("open").arg("/System/Library/CoreServices/Install Command Line Developer Tools.app").status();
                return;
            }
        }
    });
    Ok(())
}

fn stdout(args: &[&str]) -> String {
    std::process::Command::new(args[0]).args(&args[1..]).output().map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default()
}

fn git_in(dir: &Path) -> impl Fn(&[&str]) -> String + '_ {
    let bin = git();
    move |args: &[&str]| {
        bin.as_ref().and_then(|b| std::process::Command::new(b).args(args).current_dir(dir).output().ok())
            .filter(|o| o.status.success()).map(|o| String::from_utf8_lossy(&o.stdout).trim_end().to_string()).unwrap_or_default()
    }
}

fn or_home(folder: String) -> String {
    if folder.is_empty() { home().to_string_lossy().into_owned() } else { folder }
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
        let last = git(&["log", "-3", "--oneline"]);
        if !last.is_empty() {
            parts.push(format!("recent commits:\n{last}"));
        }
    }
    let mut files: Vec<String> = std::fs::read_dir(dir).into_iter().flatten().flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned()).filter(|n| !n.starts_with('.')).collect();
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
        let seen = if seen.is_empty() { String::new() } else {
            format!("Links and files recently shown in their terminal, newest last. Use one only when the request clearly refers to something shown there (the preview, that page, that link); otherwise ignore this list:\n{}\n\n", seen.iter().map(|s| format!("- {s}\n")).collect::<String>())
        };
        let here = folder_context(Path::new(&folder));
        let prompt = format!(
            "You are the action bar of a Mac terminal app. Make the request happen; never just print information.\n\
             Request: {request}\n\n\
             If it means finding or opening one of their projects, reply exactly: OPEN <absolute path>\n\
             If it means finding earlier work inside the app (a Claude session or conversation, a prompt, a note, a file), reply exactly: FIND <the few words to search for>\n\
             Otherwise reply one zsh command that does it, run from {folder}. Launch Mac apps with open -a.\n\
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

static MATCHER: std::sync::OnceLock<Mutex<intent::Matcher>> = std::sync::OnceLock::new();

fn taught_path(app: &AppHandle) -> PathBuf {
    saved_path(app).with_file_name("taught.json")
}

fn read_taught(app: &AppHandle) -> Vec<(String, String)> {
    std::fs::read_to_string(taught_path(app)).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}

fn matcher(app: &AppHandle) -> &'static Mutex<intent::Matcher> {
    MATCHER.get_or_init(|| Mutex::new(intent::Matcher::with(&read_taught(app))))
}

fn here_for(dir: &Path, projects: Vec<String>, seen: Vec<String>) -> intent::Here {
    let git = git_in(dir);
    let repo = !git(&["rev-parse", "--git-dir"]).is_empty();
    let listening = core::parse_lsof_ports(&stdout(&["lsof", "-nP", "-iTCP", "-sTCP:LISTEN", "-Fpn"]));
    let pids = listening.keys().map(|p| p.to_string()).collect::<Vec<_>>().join(",");
    let cwds: HashMap<u32, String> = if pids.is_empty() { HashMap::new() } else {
        core::lsof_records(&stdout(&["lsof", "-a", "-d", "cwd", "-p", &pids, "-Fn"])).into_iter()
            .filter_map(|(pid, f)| f.iter().find(|(t, _)| *t == 'n').map(|(_, n)| (pid, n.to_string()))).collect()
    };
    let (h, here) = (home().to_string_lossy().into_owned(), dir.to_string_lossy().into_owned());
    let mut ports: Vec<(bool, u16)> = listening.iter()
        .filter_map(|(pid, ps)| cwds.get(pid).filter(|c| Path::new(c).starts_with(&h) && **c != h).map(|c| { let away = !Path::new(c).starts_with(&here); ps.iter().map(move |p| (away, *p)) }))
        .flatten().collect();
    ports.sort();
    ports.dedup_by_key(|p| p.1);
    let apps = ["/Applications", "/Applications/Utilities", "/System/Applications", "/System/Applications/Utilities"].iter().map(PathBuf::from).chain([home().join("Applications")])
        .flat_map(|d| std::fs::read_dir(d).into_iter().flatten().flatten())
        .filter_map(|e| e.file_name().to_string_lossy().strip_suffix(".app").map(str::to_string)).collect();
    intent::Here {
        folder: here.clone(),
        git: self::git().is_some(),
        repo,
        branch: if repo { git(&["branch", "--show-current"]) } else { String::new() },
        upstream: repo && !git(&["rev-parse", "--abbrev-ref", "@{u}"]).is_empty(),
        remote: if repo { git(&["remote", "get-url", "origin"]) } else { String::new() },
        dirty: if repo { git(&["status", "--porcelain"]).lines().filter_map(|l| l.get(3..)).map(|p| p.rsplit(" -> ").next().unwrap_or(p).trim_matches('"').to_string()).collect() } else { Vec::new() },
        branches: if repo { git(&["branch", "--format=%(refname:short)"]).lines().map(str::to_string).collect() } else { Vec::new() },
        tools: project_tools(dir),
        ports: ports.into_iter().map(|p| p.1).collect(),
        seen,
        apps,
        projects,
    }
}

#[derive(Serialize)]
struct Understood {
    id: String,
    act: Option<intent::Act>,
    unsure: Vec<intent::Ranked>,
}

#[tauri::command]
fn is_action(app: AppHandle, query: String) -> Option<&'static str> {
    if intent::settings_patch(&query, &serde_json::json!({}), &[]).is_some_and(|p| p.as_object().is_some_and(|o| !o.is_empty())) {
        return Some("settings");
    }
    (intent::imperative(&query) || matcher(&app).lock().unwrap().pick(&query).is_ok()).then_some("command")
}

#[tauri::command]
async fn understand(app: AppHandle, request: String, folder: String, projects: Vec<String>, seen: Vec<String>) -> Result<Understood, String> {
    let dir = PathBuf::from(or_home(folder));
    tauri::async_runtime::spawn_blocking(move || {
        let picked = matcher(&app).lock().unwrap().pick(&request);
        match picked {
            Ok(r) => Understood { act: Some(intent::resolve(&r.id, &request, &here_for(&dir, projects, seen))), id: r.id, unsure: Vec::new() },
            Err(unsure) => Understood { id: String::new(), act: None, unsure },
        }
    })
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
async fn teach(app: AppHandle, request: String, id: String, folder: String, projects: Vec<String>, seen: Vec<String>) -> Result<intent::Act, String> {
    let dir = PathBuf::from(or_home(folder));
    tauri::async_runtime::spawn_blocking(move || {
        let mut taught = read_taught(&app);
        taught.retain(|(t, _)| t != &request);
        taught.push((request.clone(), id.clone()));
        let _ = std::fs::write(taught_path(&app), serde_json::to_string(&taught).unwrap_or_default());
        *matcher(&app).lock().unwrap() = intent::Matcher::with(&taught);
        intent::resolve(&id, &request, &here_for(&dir, projects, seen))
    })
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
async fn running_commands(st: State<'_, App>) -> Result<Vec<RunView>, ()> {
    let live: Vec<(RunView, u32)> = st.runs.lock().unwrap().values_mut()
        .filter_map(|r| matches!(r.child.try_wait(), Ok(None)).then(|| (r.view.clone(), r.child.id()))).collect();
    let mut list = tauri::async_runtime::spawn_blocking(move || {
        let home = home().to_string_lossy().into_owned();
        live.into_iter().map(|(mut v, pid)| {
            let tail = std::fs::read(&v.log).map(|b| String::from_utf8_lossy(&b[b.len().saturating_sub(4096)..]).into_owned()).unwrap_or_default();
            let lsof = if tail.trim().is_empty() { stdout(&["lsof", "-g", &pid.to_string(), "-a", "-d", "0-255", "-Fn"]) } else { String::new() };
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
        let _ = std::process::Command::new("kill").args(["-TERM", &format!("-{}", r.child.id())]).status();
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
        let child = std::os::unix::process::CommandExt::process_group(std::process::Command::new(shell()).args(["-lc", &cmd]).current_dir(&folder), 0)
            .stdin(std::process::Stdio::null()).stdout(out).stderr(err).spawn().map_err(|e| e.to_string())?;
        let title = if title.trim().is_empty() { cmd.clone() } else { title.trim().to_string() };
        let view = RunView { id, key: key.clone(), title, cmd: cmd.clone(), folder: folder.clone(), at, log: log.to_string_lossy().into_owned(), doing: String::new() };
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
        let mut items: Vec<Item> = core::recent_sessions(&kept, 4).into_iter().map(|(id, title, k)| {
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
    harness::saved_in(&home(), folder, 5).into_iter().find_map(|s| s.title)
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
    Ok((find_icon(Path::new(&path)).map(|p| p.to_string_lossy().into()), category(Path::new(&path)).into()))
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
    ai: bool,
    bg: String,
}

impl Default for Settings {
    fn default() -> Self {
        Settings { see_through: 5, font_size: 0, panel_size: 0, fit_screen: false, screen_sizes: Default::default(), font: String::new(), suggest_on_open: true, prompt_row: true, ai: true, bg: String::new() }
    }
}

static INODES: std::sync::LazyLock<Mutex<HashMap<String, u64>>> = std::sync::LazyLock::new(Default::default);

fn folder_moves(paths: &[String]) -> Vec<(String, Option<String>)> {
    use std::os::unix::fs::MetadataExt;
    let mut known = INODES.lock().unwrap();
    let mut moves = Vec::new();
    for p in paths {
        if let Ok(m) = std::fs::metadata(p) {
            known.insert(p.clone(), m.ino());
            continue;
        }
        let Some(ino) = known.remove(p) else { continue };
        let renamed = Path::new(p).parent().and_then(|dir| std::fs::read_dir(dir).ok()).and_then(|entries| {
            entries.flatten().map(|e| e.path()).find(|e| e.is_dir() && std::fs::metadata(e).is_ok_and(|m| m.ino() == ino))
        });
        let renamed = renamed.map(|r| r.to_string_lossy().into_owned());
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
    if let Some(patch) = intent::settings_patch(&request, &current, &themes) {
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
                std::process::Command::new(shell()).args(["-lc", &format!("gh pr view {} --json number,url,state", shell_quote(&b))]).current_dir(&f).output()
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

fn watch(app: &AppHandle, st: &App, folder: &str) -> Result<(), String> {
    let mut ws = st.watchers.lock().unwrap();
    if ws.contains_key(folder) {
        return Ok(());
    }
    let (app2, root, cmds) = (app.clone(), PathBuf::from(folder), st.last_cmd.clone());
    let key = folder.to_string();
    let mut w = notify::recommended_watcher(move |res: notify::Result<notify::Event>| {
        let Ok(ev) = res else { return };
        if !matches!(ev.kind, EventKind::Create(_) | EventKind::Modify(_)) {
            return;
        }
        for p in ev.paths {
            let Ok(rel) = p.strip_prefix(&root) else { continue };
            if is_ignored(rel) || !p.is_file() {
                continue;
            }
            let name = name_of(&p.to_string_lossy());
            let low = name.to_lowercase();
            if low.contains("icon") || low.contains("logo") || low.contains("favicon") {
                if let Some(i) = find_icon(&root) {
                    let _ = app2.emit("icon", (&key, i.to_string_lossy()));
                }
            }
            if !is_asset(&p, &root) {
                continue;
            }
            let a = Asset {
                folder: key.clone(),
                path: p.to_string_lossy().into(),
                name,
                kind: kind_of(&p).into(),
                size: std::fs::metadata(&p).map(|m| m.len()).unwrap_or(0),
                at: now(),
                by: cmds.lock().unwrap().get(&key).cloned().unwrap_or_default(),
            };
            let _ = app2.emit("asset", a);
        }
    })
    .map_err(|e| e.to_string())?;
    w.watch(Path::new(folder), RecursiveMode::Recursive).map_err(|e| e.to_string())?;
    ws.insert(folder.to_string(), w);
    Ok(())
}

#[tauri::command]
fn pty_open(app: AppHandle, st: State<App>, id: String, cols: u16, rows: u16) -> Result<Vec<Pick>, String> {
    if st.sessions.lock().unwrap().contains_key(&id) {
        return Ok(vec![]);
    }
    let pair = native_pty_system()
        .openpty(PtySize { rows, cols, pixel_width: 0, pixel_height: 0 })
        .map_err(|e| e.to_string())?;
    let mut cmd = CommandBuilder::new(shell());
    cmd.arg("-l");
    let folder = folder_of(&id).to_string();
    let cwd = nearest_dir(Path::new(&folder));
    if cwd != Path::new(&folder) {
        cmd.env("RUME_GONE", &folder);
    }
    cmd.cwd(&cwd);
    cmd.env("RUME_GIT", git().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default());
    cmd.env("TERM", "xterm-256color");
    cmd.env("COLORTERM", "truecolor");
    cmd.env("TERM_PROGRAM", "rume");
    // Rume lists the folders itself, so shells open one level down and skip login greetings guarded on SHLVL 1.
    cmd.env("SHLVL", "1");
    if shell().ends_with("/zsh") {
        let dir = saved_path(&app).with_file_name("shell");
        let files = [(".zshenv", include_str!("../shell/zshenv")), (".zprofile", include_str!("../shell/zprofile")), (".zshrc", include_str!("../shell/zshrc"))];
        if std::fs::create_dir_all(&dir).is_ok() && files.iter().all(|(f, body)| std::fs::write(dir.join(f), body).is_ok()) {
            cmd.env("ZDOTDIR", &dir);
        }
    }
    let child = pair.slave.spawn_command(cmd).map_err(|e| e.to_string())?;
    drop(pair.slave);
    let mut reader = pair.master.try_clone_reader().map_err(|e| e.to_string())?;
    let writer = pair.master.take_writer().map_err(|e| e.to_string())?;
    let (app2, id2) = (app.clone(), id.clone());
    let (asset_folder, cmds) = (folder.clone(), st.last_cmd.clone());
    std::thread::spawn(move || {
        let mut buf = [0u8; 16384];
        let mut carry: Vec<u8> = Vec::new();
        let mut seen: std::collections::HashSet<String> = Default::default();
        let mut tail = String::new();
        while let Ok(n) = reader.read(&mut buf) {
            if n == 0 {
                break;
            }
            carry.extend_from_slice(&buf[..n]);
            let upto = match std::str::from_utf8(&carry) {
                Ok(_) => carry.len(),
                Err(e) if e.error_len().is_none() => e.valid_up_to(),
                Err(_) => carry.len(),
            };
            let text = String::from_utf8_lossy(&carry[..upto]).into_owned();
            carry.drain(..upto);
            tail.push_str(&text);
            for p in printed_paths(&tail) {
                let full = p.strip_prefix("~/").map(|r| home().join(r)).unwrap_or_else(|| PathBuf::from(&p));
                let full = std::fs::canonicalize(&full).unwrap_or(full);
                let key = full.to_string_lossy().into_owned();
                let Ok(meta) = std::fs::metadata(&full) else { continue };
                let fresh = meta.modified().ok().and_then(|t| t.elapsed().ok()).is_some_and(|d| d.as_secs() < 600);
                if !meta.is_file() || !fresh || !is_asset(&full, Path::new(&asset_folder)) || !seen.insert(key.clone()) {
                    continue;
                }
                let _ = app2.emit("asset", Asset {
                    folder: asset_folder.clone(),
                    name: name_of(&key),
                    kind: kind_of(&full).into(),
                    size: meta.len(),
                    at: now(),
                    by: cmds.lock().unwrap().get(&asset_folder).cloned().unwrap_or_default(),
                    path: key,
                });
            }
            if tail.len() > 512 {
                let cut = tail.char_indices().map(|(i, _)| i).find(|&i| i >= tail.len() - 512).unwrap_or(0);
                tail.drain(..cut);
            }
            let _ = app2.emit("pty", (&id2, text));
        }
        let _ = app2.emit("pty-exit", &id2);
    });
    st.sessions.lock().unwrap().insert(id.clone(), Session { writer, master: pair.master, child, line: String::new() });
    watch(&app, &st, &folder)?;
    let picks = picks_for(&st, &folder, None);
    record(&app, &st, &folder, None);
    Ok(picks)
}

#[tauri::command]
fn pty_write(app: AppHandle, st: State<App>, id: String, data: String) -> Result<(), String> {
    let mut ss = st.sessions.lock().unwrap();
    let s = ss.get_mut(&id).ok_or("no session")?;
    let cmd = feed_input(&mut s.line, &data);
    s.writer.write_all(data.as_bytes()).map_err(|e| e.to_string())?;
    drop(ss);
    if let Some(cmd) = cmd {
        let folder = folder_of(&id);
        st.last_cmd.lock().unwrap().insert(folder.to_string(), cmd.clone());
        record(&app, &st, folder, Some(cmd.clone()));
        let _ = app.emit("command", (&id, cmd));
    }
    Ok(())
}

#[tauri::command]
fn pty_resize(st: State<App>, id: String, cols: u16, rows: u16) -> Result<(), String> {
    let ss = st.sessions.lock().unwrap();
    let s = ss.get(&id).ok_or("no session")?;
    s.master.resize(PtySize { rows, cols, pixel_width: 0, pixel_height: 0 }).map_err(|e| e.to_string())
}

#[tauri::command]
fn pty_close(st: State<App>, id: String) {
    let mut ss = st.sessions.lock().unwrap();
    if let Some(mut s) = ss.remove(&id) {
        let _ = s.child.kill();
    }
    let folder = folder_of(&id);
    if !ss.keys().any(|k| folder_of(k) == folder) {
        st.watchers.lock().unwrap().remove(folder);
    }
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
        Some(dir) => core::rank_files(&project_files(&dir), &query, if kind.is_some() { 30 } else { 5 })
            .into_iter()
            .map(|rel| Item { kind: "file".into(), title: name_of(&rel), sub: rel.clone(), folder: dir.clone(), path: Some(format!("{dir}/{rel}")) })
            .collect(),
        None => Vec::new(),
    };
    let sessions: Vec<Item> = if kind.as_deref().is_none_or(|k| k == "session") {
        fresh_prompts(st);
        let kept = kept_sessions(st);
        core::session_hits(&st.prompts.lock().unwrap(), &kept, &query, 5).into_iter().map(|h| {
            let sub = [h.harness.as_str(), &name_of(&h.folder), &h.said].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · ");
            Item { kind: "session".into(), title: h.title.unwrap_or_else(|| h.said.clone()), sub, folder: h.folder, path: Some(h.session) }
        }).collect()
    } else { Vec::new() };
    let rest: Vec<Item> = find_in(st, query, extra, kind).into_iter().filter(|i| i.path.is_none() || !code.iter().any(|c| c.path == i.path)).collect();
    let mut all = sessions;
    all.extend(code);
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

#[tauri::command]
async fn ask(query: String, snippets: Vec<Item>, harness: String) -> Result<(String, Option<String>), String> {
    let mut folders: Vec<String> = snippets.iter().take(15).map(|s| s.folder.clone()).filter(|f| !f.is_empty()).collect();
    folders.dedup();
    let said = ask_snippets(query, snippets, harness).await?;
    let folder = named_folder(&said, &folders);
    Ok((said, folder))
}

fn qq_prompt(query: &str, folder: &str, here: &str, cmds: &[String], prompts: &[String], doing: &str) -> String {
    let mut p = format!(
        "Quick question from someone working in a Mac terminal. Answer it.\n\
         Question: {query}\n\n\
         How to answer: plain English, two to four short lines, the answer first. \
         No preamble, no recap, no headings, no lists. Use a technical word only when the answer cannot be said without it, \
         and then say what it means in a few words. If the context below does not cover it, answer from what you know, \
         or look it up if you can. You can only answer: never run, change or create anything.\n\
         Formatting: wrap file names, paths and short code in `backticks`. Put a command they could run on its own in a \
         ``` block. Bold the one most important phrase with **double stars**. Nothing else.\n\n\
         What they are doing right now, use it when it helps:\nFolder: {folder}\n"
    );
    if !doing.is_empty() {
        p += &format!("Running: {doing}\n");
    }
    if !here.is_empty() {
        p += &format!("{here}\n");
    }
    if !cmds.is_empty() {
        p += &format!("Recent commands here:\n{}\n", cmds.iter().map(|c| format!("- {c}\n")).collect::<String>());
    }
    if !prompts.is_empty() {
        p += &format!("Last prompts they gave an AI here:\n{}\n", prompts.iter().map(|c| format!("- {c}\n")).collect::<String>());
    }
    p
}

#[tauri::command]
async fn quick_question(st: State<'_, App>, query: String, folder: String, harness: String, doing: String) -> Result<String, String> {
    let folder = or_home(folder);
    let cmds: Vec<String> = st.events.lock().unwrap().iter().rev().filter(|e| e.folder == folder).filter_map(|e| e.cmd.clone()).take(8).collect();
    let prompts: Vec<String> = st.prompts.lock().unwrap().iter().rev().filter(|p| p.folder == folder).map(|p| p.text.chars().take(200).collect()).take(3).collect();
    tauri::async_runtime::spawn_blocking(move || {
        let here = folder_context(Path::new(&folder));
        ask_only(&harness, &qq_prompt(&query, &name_of(&folder), &here, &cmds, &prompts, &doing))
    })
    .await
    .map_err(|e| e.to_string())?
}

async fn ask_snippets(query: String, snippets: Vec<Item>, harness: String) -> Result<String, String> {
    let list: String = snippets
        .iter()
        .take(15)
        .enumerate()
        .map(|(i, s)| format!("{}. [{}] {} (folder: {}) {}\n", i + 1, s.kind, s.title, name_of(&s.folder), s.sub))
        .collect();
    let prompt = format!(
        "Someone is searching their own past work on this Mac.\nQuestion: {query}\n\nClosest matches from a local search:\n{list}\nAnswer in one or two plain sentences: which folder, and what was done there. If nothing fits, say so. No markdown."
    );
    tauri::async_runtime::spawn_blocking(move || ask_harness(&harness, &prompt)).await.map_err(|e| e.to_string())?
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
        harness::saved_in(&home(), &folder, 12).into_iter()
            .filter(|s| !s.name.is_empty())
            .map(|s| SavedSession { file: s.file.to_string_lossy().into_owned(), name: s.name, at: s.at })
            .collect()
    })
    .await
    .unwrap_or_default()
}

#[tauri::command]
fn look_up(window: tauri::WebviewWindow, word: String, x: f64, y: f64, font: String, size: f64) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        let view = window.ns_view().map_err(|e| e.to_string())? as usize;
        window.run_on_main_thread(move || unsafe {
            use objc2::{msg_send, runtime::AnyObject, AnyThread};
            use objc2_app_kit::{NSFont, NSFontAttributeName};
            use objc2_foundation::{NSAttributedString, NSDictionary, NSPoint, NSRect, NSString};
            let view = view as *mut AnyObject;
            let bounds: NSRect = msg_send![view, bounds];
            let flipped: bool = msg_send![view, isFlipped];
            let at = NSPoint::new(x, if flipped { y } else { bounds.size.height - y });
            let face = NSFont::fontWithName_size(&NSString::from_str(&font), size).or_else(|| NSFont::userFixedPitchFontOfSize(size));
            let attrs = face.map(|f| NSDictionary::from_slices(&[NSFontAttributeName], &[&*f as &AnyObject]));
            let text = NSAttributedString::initWithString_attributes(NSAttributedString::alloc(), &NSString::from_str(&word), attrs.as_deref());
            let _: () = msg_send![view, showDefinitionForAttributedString: &*text, atPoint: at];
        }).map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn agent_in(shell: u32) -> Option<(&'static harness::Harness, u32)> {
    harness::under(&parse_ps(&stdout(&["ps", "-axww", "-o", "pid=,ppid=,etime=,command="])), shell)
}

fn shell_of(st: &App, id: &str) -> Option<u32> {
    st.sessions.lock().unwrap().get(id).and_then(|s| s.child.process_id())
}

#[tauri::command]
fn agents() -> Vec<&'static str> {
    harness::ALL.iter().map(|h| h.bin).collect()
}

#[tauri::command]
async fn agent_in_tab(st: State<'_, App>, id: String) -> Result<Option<String>, String> {
    let Some(shell) = shell_of(&st, &id) else { return Ok(None) };
    tauri::async_runtime::spawn_blocking(move || agent_in(shell).map(|(h, _)| h.bin.to_string())).await.map_err(|e| e.to_string())
}

#[derive(Serialize, Default)]
struct Named {
    pid: Option<u32>,
    agent: Option<String>,
    name: Option<String>,
}

#[tauri::command]
async fn agent_name(st: State<'_, App>, id: String, pid: Option<u32>, agent: Option<String>) -> Result<Named, String> {
    let shell = shell_of(&st, &id);
    tauri::async_runtime::spawn_blocking(move || {
        let known = pid.zip(agent.as_deref().and_then(harness::named)).map(|(p, h)| (h, p));
        let Some((h, pid)) = known.or_else(|| shell.and_then(agent_in)) else { return Named::default() };
        match h.live_name(&home(), pid) {
            Some(name) => Named { pid: Some(pid), agent: Some(h.bin.into()), name },
            None => Named::default(),
        }
    })
    .await
    .map_err(|e| e.to_string())
}

// ponytail: takes the newest session saved for the chat's folder; two chats of one agent in one folder at once may pick the other one.
#[tauri::command]
async fn carry_chat(st: State<'_, App>, id: String, to: String) -> Result<(String, String), String> {
    let shell = shell_of(&st, &id).ok_or("this tab has no shell")?;
    let typed: Vec<String> = st.events.lock().unwrap().iter().rev().filter_map(|e| e.cmd.clone()).take(500).collect();
    tauri::async_runtime::spawn_blocking(move || {
        let (agent, pid) = agent_in(shell).ok_or("no agent chat is running in this tab")?;
        let cwd = stdout(&["lsof", "-a", "-p", &pid.to_string(), "-d", "cwd", "-Fn"])
            .lines().find_map(|l| l.strip_prefix('n').map(str::to_string)).ok_or("couldn't see where this chat runs")?;
        let session = agent.carry(&home(), &cwd, &to)?;
        let recent: Vec<&str> = typed.iter().rev().map(String::as_str).collect();
        agent.resume_command(&recent, &session).map(|cmd| (session, cmd)).ok_or(format!("{} can't resume a chat", agent.bin))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn folder_tasks(st: State<'_, App>, folder: String) -> Result<Vec<Task>, String> {
    let shells: Vec<(u32, String)> = st.sessions.lock().unwrap().iter()
        .filter(|(id, _)| folder_of(id) == folder)
        .filter_map(|(id, s)| Some((s.child.process_id()?, id.clone())))
        .collect();
    if shells.is_empty() {
        return Ok(Vec::new());
    }
    tauri::async_runtime::spawn_blocking(move || {
        let procs = parse_ps(&stdout(&["ps", "-axww", "-o", "pid=,ppid=,etime=,command="]));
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
        let ports = parse_lsof_ports(&stdout(&["lsof", "-a", "-p", &list, "-iTCP", "-sTCP:LISTEN", "-P", "-n", "-Fpn"]));
        find_tasks(&procs, &shells, &files, &ports)
    })
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
async fn peek(path: String) -> String {
    tauri::async_runtime::spawn_blocking(move || peek_file(&path)).await.unwrap_or_default()
}

fn diff_of(path: &str) -> Option<String> {
    let p = Path::new(path);
    let run = git_in(p.parent()?);
    if run(&["rev-parse", "--git-dir"]).is_empty() {
        return None;
    }
    let name = p.file_name()?.to_str()?;
    if !run(&["ls-files", "--", name]).is_empty() {
        return Some(run(&["diff", "HEAD", "--", name]));
    }
    let text = std::fs::read_to_string(p).ok()?;
    Some(format!("new file, not committed yet\n@@ @@\n{}", text.lines().map(|l| format!("+{l}\n")).collect::<String>()))
}

#[tauri::command]
async fn file_diff(path: String) -> Option<String> {
    tauri::async_runtime::spawn_blocking(move || diff_of(&path)).await.ok().flatten()
}

#[tauri::command]
async fn read_file(path: String) -> Option<String> {
    tauri::async_runtime::spawn_blocking(move || {
        if std::fs::metadata(&path).ok()?.len() > 4_000_000 {
            return None;
        }
        let bytes = std::fs::read(&path).ok()?;
        (!bytes.iter().take(8000).any(|&b| b == 0)).then(|| String::from_utf8_lossy(&bytes).into_owned())
    })
    .await
    .ok()
    .flatten()
}

#[tauri::command]
async fn write_file(path: String, text: String) -> Result<(), String> {
    std::fs::write(&path, text).map_err(|e| e.to_string())
}

type Listing =(std::time::Instant, Vec<(String, u64)>);
static PROJECT_FILES: std::sync::LazyLock<Mutex<HashMap<String, Listing>>> = std::sync::LazyLock::new(Default::default);

fn project_files(dir: &str) -> Vec<(String, u64)> {
    let mut cache = PROJECT_FILES.lock().unwrap();
    if let Some((_, files)) = cache.get(dir).filter(|(at, _)| at.elapsed().as_secs() < 15) {
        return files.clone();
    }
    let root = Path::new(dir);
    let listed = git_in(root)(&["ls-files", "-co", "--exclude-standard"]);
    let files: Vec<(String, u64)> = listed
        .lines()
        .take(20_000)
        .map(|rel| {
            let at = std::fs::metadata(root.join(rel)).and_then(|m| m.modified()).ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_millis() as u64);
            (rel.to_string(), at)
        })
        .collect();
    cache.insert(dir.to_string(), (std::time::Instant::now(), files.clone()));
    files
}

fn peek_file(path: &str) -> String {
    use std::io::Read;
    let p = Path::new(path);
    let file = if p.is_dir() { ["README.md", "readme.md"].iter().map(|f| p.join(f)).find(|f| f.is_file()) } else { Some(p.to_path_buf()) };
    let mut buf = Vec::new();
    file.and_then(|f| std::fs::File::open(f).ok()).and_then(|f| f.take(16 * 1024).read_to_end(&mut buf).ok());
    peek_text(&buf, 40).unwrap_or_default()
}

#[tauri::command]
fn open_file(path: String, reveal: bool) -> Result<(), String> {
    let args: &[&str] = if reveal { &["-R", &path] } else { &[&path] };
    let out = std::process::Command::new("/usr/bin/open").args(args).output().map_err(|e| e.to_string())?;
    if out.status.success() { Ok(()) } else { Err(String::from_utf8_lossy(&out.stderr).trim().to_string()) }
}

#[tauri::command]
fn read_log(path: String, from: u64) -> Result<(String, u64), String> {
    use std::io::{Read, Seek, SeekFrom};
    let mut f = std::fs::File::open(&path).map_err(|e| e.to_string())?;
    let len = f.metadata().map_err(|e| e.to_string())?.len();
    let start = if from == 0 || from > len { len.saturating_sub(64 * 1024) } else { from };
    f.seek(SeekFrom::Start(start)).map_err(|e| e.to_string())?;
    let mut buf = Vec::new();
    f.take(1 << 20).read_to_end(&mut buf).map_err(|e| e.to_string())?;
    Ok((String::from_utf8_lossy(&buf).into_owned(), start + buf.len() as u64))
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .manage(App::default())
        .setup(|app| {
            if let Ok(dir) = app.path().app_data_dir() {
                if let Some(parent) = dir.parent() {
                    move_old_data(&parent.join("net.webmatrices.burrow"), &dir);
                }
            }
            Ok(())
        })
        .menu(menu)
        .on_menu_event(|app, e| {
            let _ = app.emit("menu", e.id().as_ref());
        })
        .invoke_handler(tauri::generate_handler![load, save_log, save_image, copy_image, palette_home, clone_repo, command_for, understand, is_action, follow_folders, quick_question, carry_chat, agents, agent_in_tab, agent_name, resume_for, look_up, teach,run_command, stop_run, history, history_opened, running_commands, ready_harness, git_ready, install_git, projects, themes, theme_css, set_theme, copy_theme, install_theme, tint, colors, quit_now, phrases, answer_here, add_folder, index, statements, suggest_now, set_settings, tune, prompt_extra, hide_folder, pty_open, pty_write, pty_resize, pty_close, find, ask, folder_sessions, folder_tasks, read_log, open_file, peek, read_file, write_file, file_diff])
        .run(tauri::generate_context!())
        .expect("error while running Rume");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quick_questions_cannot_run_or_change_anything() {
        let claude = answer_args("claude").join(" ");
        let tools = claude.split("--tools ").nth(1).unwrap().split(' ').next().unwrap();
        for bad in ["Bash", "Edit", "Write", "NotebookEdit", "Task"] {
            assert!(!tools.contains(bad), "{bad} in {tools}");
        }
        assert!(claude.starts_with("-p "));
        let codex = answer_args("codex");
        assert_eq!(codex.first(), Some(&"exec"));
        assert_eq!(codex.last(), Some(&"-"));
        assert!(codex.windows(2).any(|w| w == ["--sandbox", "read-only"]));
    }

    #[test]
    fn quick_questions_carry_the_moment_and_the_plain_style() {
        let p = qq_prompt("why is the build red", "beta-tool", "branch main, 2 files changed", &["bun run tauri build".into()], &["fix the tooltip".into()], "claude in tab 2");
        for part in ["why is the build red", "beta-tool","branch main, 2 files changed", "bun run tauri build", "fix the tooltip", "claude in tab 2"] {
            assert!(p.contains(part), "{part}");
        }
        assert!(p.contains("plain English") && p.contains("two to four"));
        let bare = qq_prompt("what is a mutex", "~", "", &[], &[], "");
        assert!(!bare.contains("Recent commands") && !bare.contains("Last prompts"));
    }

    #[test]
    fn folders_that_move_or_vanish_are_noticed() {
        let d = std::env::temp_dir().join(format!("rume-moves-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        for n in ["a", "b", "c"] {
            std::fs::create_dir_all(d.join(n)).unwrap();
        }
        let s = |n: &str| d.join(n).to_string_lossy().into_owned();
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
    fn diffs_show_edits_new_files_and_nothing_outside_git() {
        let d = std::env::temp_dir().join(format!("rume-diff-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("repo")).unwrap();
        std::fs::create_dir_all(d.join("plain")).unwrap();
        let repo = d.join("repo");
        let git = |args: &[&str]| assert!(std::process::Command::new("git").args(args).current_dir(&repo).output().unwrap().status.success());
        git(&["init", "-q"]);
        std::fs::write(repo.join("a.txt"), "one\ntwo\n").unwrap();
        std::fs::write(repo.join("same.txt"), "same\n").unwrap();
        git(&["add", "."]);
        git(&["-c", "user.name=t", "-c", "user.email=t@t", "commit", "-qm", "x"]);
        std::fs::write(repo.join("a.txt"), "one\nthree\n").unwrap();
        std::fs::write(repo.join("new.txt"), "fresh\n").unwrap();
        std::fs::write(d.join("plain/b.txt"), "b\n").unwrap();
        let s = |p: PathBuf| p.to_string_lossy().into_owned();

        let edit = diff_of(&s(repo.join("a.txt"))).unwrap();
        assert!(edit.contains("-two") && edit.contains("+three"), "{edit}");
        assert!(diff_of(&s(repo.join("new.txt"))).unwrap().contains("+fresh"));
        assert_eq!(diff_of(&s(repo.join("same.txt"))).unwrap(), "");
        assert_eq!(diff_of(&s(d.join("plain/b.txt"))), None);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn shell_hook_reads_branch_without_git() {
        let d = std::env::temp_dir().join(format!("rume-hook-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("repo/.git")).unwrap();
        std::fs::create_dir_all(d.join("repo/src/deep")).unwrap();
        std::fs::write(d.join("repo/.git/HEAD"), "ref: refs/heads/feat/search\n").unwrap();
        std::fs::create_dir_all(d.join("detached/.git")).unwrap();
        std::fs::write(d.join("detached/.git/HEAD"), "3f2a9c1d00aa\n").unwrap();
        std::fs::write(d.join("zshrc"), include_str!("../shell/zshrc")).unwrap();
        let run = |dir: &str| {
            let out = std::process::Command::new("/bin/zsh").args(["-f", "-c", &format!("HOME={0}; source {0}/zshrc; cd {0}/{dir}; _rume_branch", d.display())])
                .env("PATH", "/nonexistent").output().unwrap();
            String::from_utf8_lossy(&out.stdout).trim().to_string()
        };
        assert_eq!(run("repo/src/deep"), "feat/search");
        assert_eq!(run("detached"), "3f2a9c1");
        assert_eq!(run(""), "");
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
        let git = |args: &[&str]| { std::process::Command::new("git").args(args).current_dir(d.path()).output().unwrap(); };
        git(&["init", "-q", "-b", "main"]);
        std::fs::write(d.path().join("notes.txt"), "first line\n").unwrap();
        let ctx = folder_context(d.path());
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
