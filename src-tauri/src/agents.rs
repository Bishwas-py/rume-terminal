use super::*;

pub(crate) fn procs_within(age: Duration) -> Vec<core::Proc> {
    static CACHE: LazyLock<Mutex<core::Recent<Vec<core::Proc>>>> = LazyLock::new(Default::default);
    CACHE.lock().unwrap().get(Instant::now(), age, || parse_ps(&stdout(&["ps", "-axww", "-o", "pid=,ppid=,etime=,command="]))).clone()
}

pub(crate) fn procs() -> Vec<core::Proc> {
    procs_within(Duration::from_secs(1))
}

pub(crate) fn agent_in(shell: u32) -> Option<(&'static harness::Harness, u32)> {
    harness::under(&procs(), shell)
}

pub(crate) fn live_agent(shell: Option<u32>) -> Result<(&'static harness::Harness, u32), String> {
    shell.and_then(agent_in).ok_or_else(|| "no agent is running in this tab".into())
}

pub(crate) fn shell_of(st: &App, id: &str) -> Option<u32> {
    st.sessions.lock().unwrap().get(id).and_then(|s| s.child.process_id())
}

fn clip(app: &AppHandle, text: String) -> Result<(), String> {
    use tauri_plugin_clipboard_manager::ClipboardExt;
    app.clipboard().write_text(text).map_err(|e| e.to_string())
}

#[tauri::command]
pub(crate) fn agents() -> Vec<&'static str> {
    harness::ALL.iter().map(|h| h.bin).collect()
}

#[tauri::command]
pub(crate) async fn agent_in_tab(st: State<'_, App>, id: String) -> Result<Option<String>, String> {
    let Some(shell) = shell_of(&st, &id) else { return Ok(None) };
    tauri::async_runtime::spawn_blocking(move || agent_in(shell).map(|(h, _)| h.bin.to_string())).await.map_err(|e| e.to_string())
}

#[tauri::command]
pub(crate) async fn copy_last_block(app: AppHandle, id: String) -> Result<usize, String> {
    let shell = shell_of(&app.state::<App>(), &id);
    tauri::async_runtime::spawn_blocking(move || {
        let (agent, pid) = live_agent(shell)?;
        let reply = agent.live_transcript(&home(), pid).and_then(|t| transcript::last_reply(&t)).ok_or(format!("couldn't read {}'s last reply", agent.bin))?;
        let text = transcript::last_block(&reply).ok_or(format!("{}'s last reply has no code block", agent.bin))?;
        let lines = text.lines().count();
        clip(&app, text)?;
        Ok(lines)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub(crate) async fn session_assets(app: AppHandle, id: String) -> Result<Vec<Asset>, String> {
    let shell = shell_of(&app.state::<App>(), &id);
    let (folder, by) = (folder_of(&id).to_string(), app.state::<App>().last_cmd.lock().unwrap().get(folder_of(&id)).cloned().unwrap_or_default());
    tauri::async_runtime::spawn_blocking(move || {
        let Ok((agent, pid)) = live_agent(shell) else { return Ok(Vec::new()) };
        let made = agent.live_transcript(&home(), pid).map(|t| transcript::written_paths(&t)).unwrap_or_default();
        let since = agent.live_started(&home(), pid).unwrap_or(0);
        Ok(made.into_iter().filter_map(|p| {
            let full = core::expand(&p, &home());
            let kind = kind_of(&full);
            let meta = std::fs::metadata(&full).ok().filter(|m| m.is_file() && m.len() > 0 && matches!(kind, "image" | "video" | "audio" | "doc"))?;
            let at = meta.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_millis() as u64);
            if at < since { return None; }
            Some(Asset { folder: folder.clone(), path: full.to_string_lossy().into(), name: name_of(&p), kind: kind.into(), size: meta.len(), at, by: by.clone() })
        }).take(80).collect())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub(crate) fn copy_text(app: AppHandle, text: String) -> Result<(), String> {
    clip(&app, text)
}

#[derive(Serialize, Default)]
pub(crate) struct Named {
    pid: Option<u32>,
    agent: Option<String>,
    name: Option<String>,
    session: Option<String>,
}

#[tauri::command]
pub(crate) async fn agent_name(st: State<'_, App>, id: String, pid: Option<u32>, agent: Option<String>) -> Result<Named, String> {
    let shell = shell_of(&st, &id);
    tauri::async_runtime::spawn_blocking(move || {
        let known = pid.zip(agent.as_deref().and_then(harness::named)).map(|(p, h)| (h, p));
        let Some((h, pid)) = known.or_else(|| live_agent(shell).ok()) else { return Named::default() };
        match h.live_name(&home(), pid) {
            Some(name) => Named { pid: Some(pid), agent: Some(h.bin.into()), name, session: h.live_session(&home(), pid) },
            None => Named::default(),
        }
    })
    .await
    .map_err(|e| e.to_string())
}

// ponytail: takes the newest session saved for the chat's folder; two chats of one agent in one folder at once may pick the other one.
#[tauri::command]
pub(crate) async fn carry_chat(st: State<'_, App>, id: String, to: String) -> Result<(String, String), String> {
    let shell = shell_of(&st, &id);
    let typed: Vec<String> = st.events.lock().unwrap().iter().rev().filter_map(|e| e.cmd.clone()).take(500).collect();
    tauri::async_runtime::spawn_blocking(move || {
        let (agent, pid) = live_agent(shell)?;
        let cwd = stdout(&["lsof", "-a", "-p", &pid.to_string(), "-d", "cwd", "-Fn"])
            .lines().find_map(|l| l.strip_prefix('n').map(str::to_string)).ok_or("couldn't see where this chat runs")?;
        let session = agent.carry(&home(), &cwd, &to)?;
        let recent: Vec<&str> = typed.iter().rev().map(String::as_str).collect();
        agent.resume_command(&recent, &session).map(|cmd| (session, cmd)).ok_or(format!("{} can't resume a chat", agent.bin))
    })
    .await
    .map_err(|e| e.to_string())?
}
