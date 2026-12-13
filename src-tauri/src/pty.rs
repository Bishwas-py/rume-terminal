use super::*;
use std::sync::atomic::{AtomicBool, Ordering};

pub(crate) static QUITTING: AtomicBool = AtomicBool::new(false);

fn watch(app: &AppHandle, st: &App, folder: &str) -> Result<(), String> {
    let mut ws = st.watchers.lock().unwrap();
    if ws.contains_key(folder) {
        return Ok(());
    }
    let (app2, root) = (app.clone(), PathBuf::from(folder));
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
        }
    })
    .map_err(|e| e.to_string())?;
    w.watch(Path::new(folder), RecursiveMode::Recursive).map_err(|e| e.to_string())?;
    ws.insert(folder.to_string(), w);
    Ok(())
}

#[tauri::command]
pub(crate) fn pty_open(app: AppHandle, st: State<App>, id: String, folder: String, cols: u16, rows: u16) -> Result<Vec<Pick>, String> {
    if st.sessions.lock().unwrap().contains_key(&id) {
        return Ok(vec![]);
    }
    let pair = native_pty_system()
        .openpty(PtySize { rows, cols, pixel_width: 0, pixel_height: 0 })
        .map_err(|e| e.to_string())?;
    let mut cmd = CommandBuilder::new(shell());
    cmd.arg("-l");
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
    std::thread::spawn(move || {
        let mut buf = [0u8; 16384];
        let mut carry: Vec<u8> = Vec::new();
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
            let _ = app2.emit("pty", (&id2, text));
        }
        if !QUITTING.load(Ordering::Relaxed) {
            let _ = app2.emit("pty-exit", &id2);
        }
    });
    st.sessions.lock().unwrap().insert(id.clone(), Session { writer, master: pair.master, child, line: String::new(), folder: folder.clone() });
    watch(&app, &st, &folder)?;
    let picks = picks_for(&st, &folder, None);
    record(&app, &st, &folder, None);
    Ok(picks)
}

#[tauri::command]
pub(crate) fn pty_write(app: AppHandle, st: State<App>, id: String, data: String) -> Result<(), String> {
    let mut ss = st.sessions.lock().unwrap();
    let s = ss.get_mut(&id).ok_or("no session")?;
    let cmd = feed_input(&mut s.line, &data);
    let at_prompt = s.child.process_id().is_some_and(|sh| s.master.process_group_leader() == Some(sh as i32));
    s.writer.write_all(data.as_bytes()).map_err(|e| e.to_string())?;
    let folder = s.folder.clone();
    drop(ss);
    let Some(cmd) = cmd.filter(|_| at_prompt) else { return Ok(()) };
    std::thread::spawn(move || {
        let st = app.state::<App>();
        st.last_cmd.lock().unwrap().insert(folder.clone(), cmd.clone());
        record(&app, &st, &folder, Some(cmd.clone()));
        let _ = app.emit("command", (&id, cmd));
    });
    Ok(())
}

#[tauri::command]
pub(crate) fn pty_resize(st: State<App>, id: String, cols: u16, rows: u16) -> Result<(), String> {
    let ss = st.sessions.lock().unwrap();
    let s = ss.get(&id).ok_or("no session")?;
    s.master.resize(PtySize { rows, cols, pixel_width: 0, pixel_height: 0 }).map_err(|e| e.to_string())
}

#[tauri::command]
pub(crate) fn pty_close(st: State<App>, id: String) {
    let mut ss = st.sessions.lock().unwrap();
    let Some(mut s) = ss.remove(&id) else { return };
    let _ = s.child.kill();
    if !ss.values().any(|o| o.folder == s.folder) {
        st.watchers.lock().unwrap().remove(&s.folder);
    }
}

#[tauri::command]
pub(crate) fn move_tab(app: AppHandle, st: State<App>, id: String, folder: String) -> Result<(), String> {
    let mut ss = st.sessions.lock().unwrap();
    let s = ss.get_mut(&id).ok_or("no session")?;
    let from = std::mem::replace(&mut s.folder, folder.clone());
    if !ss.values().any(|o| o.folder == from) {
        st.watchers.lock().unwrap().remove(&from);
    }
    drop(ss);
    watch(&app, &st, &folder)
}
