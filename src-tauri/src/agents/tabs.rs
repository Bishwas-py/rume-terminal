use crate::agents::asking::ask_harness;
use crate::agents::{registry, transcript};
use crate::os::{self, Shell, Slash};
use crate::clock::{epoch_ms, now};
use crate::expiring::Expiring;
use crate::files::kind_of;
use crate::paths::{expand, name_of};
use crate::secrets::masked;
use crate::system::process::{off_main, Proc};
use crate::terminal::tasks::{ai_name, prog, run_name};
use crate::paths::home;
use crate::state::{tab_folder, App};
use serde::Serialize;
use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Manager, State};

#[derive(Serialize, Clone)]
pub(crate) struct Asset {
    folder: String,
    path: String,
    name: String,
    kind: String,
    size: u64,
    at: u64,
    by: String,
    /// Linux: a JPEG frame of a video, because WebKitGTK won't play <video> from the asset protocol; empty otherwise
    poster: String,
}

/// One frame of a video as a small JPEG in ~/.cache/rume/posters, made once per file version with ffmpeg.
/// Empty when ffmpeg is missing or fails; the panel then falls back to <video>.
fn video_poster(video: &std::path::Path, at: u64) -> String {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    (video, at).hash(&mut h);
    let dir = home().join(".cache").join("rume").join("posters");
    let out = dir.join(format!("{:016x}.jpg", h.finish()));
    if !out.exists() {
        let _ = std::fs::create_dir_all(&dir);
        let ok = os::command("ffmpeg")
            .args(["-v", "error", "-y", "-ss", "0.8", "-i"]).arg(video)
            .args(["-frames:v", "1", "-vf", "scale=320:-2", "-q:v", "4"]).arg(&out)
            .stdin(std::process::Stdio::null()).status().is_ok_and(|s| s.success());
        if !ok || !out.exists() { return String::new(); }
    }
    out.slash()
}

pub(crate) fn procs_within(age: Duration) -> Vec<Proc> {
    static CACHE: LazyLock<Mutex<Expiring<Vec<Proc>>>> = LazyLock::new(Default::default);
    CACHE.lock().unwrap().get(Instant::now(), age, || os::procs()).clone()
}

pub(crate) fn procs() -> Vec<Proc> {
    procs_within(Duration::from_secs(1))
}

pub(crate) fn agent_in(shell: u32) -> Option<(&'static registry::Harness, u32)> {
    registry::under(&procs(), shell)
}

pub(crate) fn live_agent(shell: Option<u32>) -> Result<(&'static registry::Harness, u32), String> {
    shell.and_then(agent_in).ok_or_else(|| "no agent is running in this tab".into())
}

pub(crate) fn shell_of(st: &App, id: &str) -> Option<u32> {
    st.sessions.lock().unwrap().get(id).and_then(|s| s.child.process_id())
}

fn copy_to_clipboard(app: &AppHandle, text: String) -> Result<(), String> {
    use tauri_plugin_clipboard_manager::ClipboardExt;
    app.clipboard().write_text(text).map_err(|e| e.to_string())
}

#[tauri::command]
pub(crate) async fn agent_in_tab(st: State<'_, App>, id: String) -> Result<Option<String>, String> {
    let Some(shell) = shell_of(&st, &id) else { return Ok(None) };
    off_main(move || agent_in(shell).map(|(h, _)| h.bin.to_string())).await
}

#[tauri::command]
pub(crate) async fn copy_last_block(app: AppHandle, id: String) -> Result<usize, String> {
    let shell = shell_of(&app.state::<App>(), &id);
    off_main(move || {
        let (agent, pid) = live_agent(shell)?;
        let reply = agent.live_transcript(&home(), pid).and_then(|t| transcript::last_reply(&t)).ok_or(format!("couldn't read {}'s last reply", agent.bin))?;
        let text = transcript::last_block(&reply).ok_or(format!("{}'s last reply has no code block", agent.bin))?;
        let lines = text.lines().count();
        copy_to_clipboard(&app, text)?;
        Ok(lines)
    })
    .await?
}

#[tauri::command]
pub(crate) async fn session_assets(app: AppHandle, id: String) -> Result<Vec<Asset>, String> {
    let shell = shell_of(&app.state::<App>(), &id);
    let folder = tab_folder(&app.state::<App>(), &id);
    let by = app.state::<App>().last_cmd.lock().unwrap().get(&folder).cloned().unwrap_or_default();
    off_main(move || {
        let Ok((agent, pid)) = live_agent(shell) else { return Ok(Vec::new()) };
        let made = agent.live_transcript_file(&home(), pid).map(|f| transcript::written_paths(&f)).unwrap_or_default();
        let since = agent.live_started(&home(), pid).unwrap_or(0);
        Ok(made.into_iter().filter_map(|p| {
            let full = expand(&p, &home());
            let kind = kind_of(&full);
            let meta = std::fs::metadata(&full).ok().filter(|m| m.is_file() && m.len() > 0 && matches!(kind, "image" | "video" | "audio" | "doc"))?;
            let at = meta.modified().map_or(0, epoch_ms);
            if at < since { return None; }
            let poster = if os::LINUX && kind == "video" { video_poster(&full, at) } else { String::new() };
            Some(Asset { folder: folder.clone(), path: full.slash(), name: name_of(&p), kind: kind.into(), size: meta.len(), at, by: by.clone(), poster })
        }).take(80).collect())
    })
    .await?
}

#[tauri::command]
pub(crate) fn copy_text(app: AppHandle, text: String) -> Result<(), String> {
    copy_to_clipboard(&app, text)
}

#[tauri::command]
pub(crate) fn paste_text(app: AppHandle) -> Result<String, String> {
    use tauri_plugin_clipboard_manager::ClipboardExt;
    app.clipboard().read_text().map_err(|e| e.to_string())
}

#[derive(Serialize, Default)]
pub(crate) struct Named {
    pid: Option<u32>,
    agent: Option<String>,
    name: String,
    session: Option<String>,
    busy: bool,
}

fn cwd_of(pid: u32) -> Option<String> {
    static SEEN: LazyLock<Mutex<HashMap<u32, String>>> = LazyLock::new(Default::default);
    if let Some(c) = SEEN.lock().unwrap().get(&pid) {
        return Some(c.clone());
    }
    let cwd = os::cwd_of(&[pid]).remove(&pid)?;
    SEEN.lock().unwrap().insert(pid, cwd.clone());
    Some(cwd)
}

fn agent_named(h: &'static registry::Harness, pid: u32, secs: u64, folder: &str) -> Named {
    let (name, session) = if h.live.is_some() {
        (h.live_name(&home(), pid).flatten(), h.live_session(&home(), pid))
    } else {
        let started = now().saturating_sub((secs + 1) * 1000);
        h.live_thread(&home(), &cwd_of(pid).unwrap_or_else(|| folder.into()), started).map_or((None, None), |(id, name)| (name, Some(id)))
    };
    Named { pid: Some(pid), agent: Some(h.bin.into()), name: name.unwrap_or_else(|| h.bin.into()), session, busy: true }
}

pub(crate) fn run_label(cmd: &str, secs: u64, ai: &str, folder: &str) -> String {
    static NAMED: LazyLock<Mutex<HashMap<String, Option<String>>>> = LazyLock::new(Default::default);
    let plain = run_name(cmd);
    if ai.is_empty() || secs < 3 {
        return plain;
    }
    let mut named = NAMED.lock().unwrap();
    if let Some(n) = named.get(cmd) {
        return n.clone().unwrap_or(plain);
    }
    named.insert(cmd.to_string(), None);
    let (cmd, ai) = (cmd.to_string(), ai.to_string());
    let prompt = format!(
        "Give this running terminal process a short name of one to three lowercase words that says what it is doing, \
         like \"dev server\", \"test watcher\" or \"db migration\".\nProject folder: {}\nCommand: {}\nReply with only the name.",
        name_of(folder), masked(&cmd)
    );
    std::thread::spawn(move || {
        if let Some(n) = ask_harness(&ai, &prompt).ok().as_deref().and_then(ai_name) {
            NAMED.lock().unwrap().insert(cmd, Some(n));
        }
    });
    plain
}

pub(crate) fn name_tab(procs: &[Proc], shell: u32, folder: &str, ai: &str) -> Option<Named> {
    let me = procs.iter().find(|p| p.pid == shell)?;
    let named = match (registry::under(procs, shell), registry::foreground(procs, shell)) {
        (Some((h, pid)), _) => agent_named(h, pid, procs.iter().find(|p| p.pid == pid).map_or(0, |p| p.secs), folder),
        (None, Some(front)) => Named { name: run_label(&front.cmd, front.secs, ai, folder), ..Default::default() },
        // an idle shell is named for itself (bash), not its arguments (Rume's own startup file)
        (None, None) => Named { name: Shell::label(prog(&me.cmd)), ..Default::default() },
    };
    Some(Named { busy: registry::running(procs, shell).is_some(), ..named })
}

#[tauri::command]
pub(crate) async fn tab_names(st: State<'_, App>, ids: Vec<String>, ai: String) -> Result<HashMap<String, Named>, String> {
    let shells: Vec<(String, u32, String)> = ids.into_iter().filter_map(|id| Some((shell_of(&st, &id)?, tab_folder(&st, &id), id)).map(|(s, f, id)| (id, s, f))).collect();
    off_main(move || {
        let procs = procs();
        shells.into_iter().filter_map(|(id, shell, folder)| Some((id, name_tab(&procs, shell, &folder, &ai)?))).collect()
    })
    .await
}

#[derive(Serialize)]
pub(crate) struct Busy {
    what: String,
    agent: bool,
    title: Option<String>,
    secs: u64,
    asked: Option<String>,
}

#[tauri::command]
pub(crate) async fn tab_busy(st: State<'_, App>, id: String) -> Result<Option<Busy>, String> {
    let Some(shell) = shell_of(&st, &id) else { return Ok(None) };
    let folder = st.sessions.lock().unwrap().get(&id).map(|s| s.folder.clone()).unwrap_or_default();
    off_main(move || {
        let procs = procs();
        let (agent, p) = registry::running(&procs, shell)?;
        Some(match agent {
            Some(h) => {
                let named = agent_named(h, p.pid, p.secs, &folder);
                let asked = h.live_transcript(&home(), p.pid).and_then(|t| transcript::last_asks(&t, 1).pop());
                Busy { what: h.bin.into(), agent: true, title: (named.name != h.bin).then_some(named.name), secs: p.secs, asked }
            }
            None => Busy { what: masked(&p.cmd), agent: false, title: None, secs: p.secs, asked: None },
        })
    })
    .await
}

// ponytail: takes the newest session saved for the chat's folder; two chats of one agent in one folder at once may pick the other one.
#[tauri::command]
pub(crate) async fn carry_chat(st: State<'_, App>, id: String, to: String) -> Result<(String, String), String> {
    let shell = shell_of(&st, &id);
    let typed: Vec<String> = st.events.lock().unwrap().iter().rev().filter_map(|e| e.cmd.clone()).take(500).collect();
    off_main(move || {
        let (agent, pid) = live_agent(shell)?;
        let cwd = os::cwd_of(&[pid]).remove(&pid).ok_or("couldn't see where this chat runs")?;
        let session = agent.carry(&home(), &cwd, &to)?;
        let recent: Vec<&str> = typed.iter().rev().map(String::as_str).collect();
        agent.resume_command(&recent, &session).map(|cmd| (session, cmd)).ok_or(format!("{} can't resume a chat", agent.bin))
    })
    .await?
}
