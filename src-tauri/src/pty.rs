use super::*;
use std::sync::atomic::{AtomicBool, Ordering};

pub(crate) static QUITTING: AtomicBool = AtomicBool::new(false);

fn watch(app: &AppHandle, st: &App, folder: &str) -> Result<(), String> {
    // all of ~ would report every file any program writes anywhere under home; tabs there show their agent's files instead
    if Path::new(folder) == home() {
        return Ok(());
    }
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
            let name = name_of(&p.slash());
            let low = name.to_lowercase();
            if low.contains("icon") || low.contains("logo") || low.contains("favicon") {
                if let Some(i) = find_icon(&root) {
                    let _ = app2.emit("icon", (&key, i.slash()));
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
pub(crate) fn pty_open(app: AppHandle, st: State<App>, id: String, folder: String, cols: u16, rows: u16, row: Option<u16>) -> Result<Vec<Pick>, String> {
    if st.sessions.lock().unwrap().contains_key(&id) {
        return Ok(vec![]);
    }
    let pair = native_pty_system()
        .openpty(PtySize { rows, cols, pixel_width: 0, pixel_height: 0 })
        .map_err(|e| e.to_string())?;
    let sh = shell();
    let mut cmd = CommandBuilder::new(&sh);
    let cwd = nearest_dir(Path::new(&folder));
    if cwd != Path::new(&folder) {
        cmd.env("RUME_GONE", &folder);
    }
    cmd.cwd(&cwd);
    cmd.env("RUME_GIT", git().map(|p| p.slash()).unwrap_or_default());
    cmd.env("TERM", "xterm-256color");
    cmd.env("COLORTERM", "truecolor");
    cmd.env("TERM_PROGRAM", "rume");
    // Rume lists the folders itself, so shells open one level down and skip login greetings guarded on SHLVL 1.
    cmd.env("SHLVL", "1");
    let kind = Shell::of(&sh);
    let dir = saved_path(&app).with_file_name("shell");
    let ready = !kind.files().is_empty() && std::fs::create_dir_all(&dir).is_ok() && kind.files().iter().all(|(f, body)| std::fs::write(dir.join(f), body).is_ok());
    let dir = ready.then_some(dir.as_path());
    cmd.args(kind.args(dir));
    for (k, v) in kind.env(dir) {
        cmd.env(k, v);
    }
    let child = pair.slave.spawn_command(cmd).map_err(|e| e.to_string())?;
    drop(pair.slave);
    let mut reader = pair.master.try_clone_reader().map_err(|e| e.to_string())?;
    let writer = pair.master.take_writer().map_err(|e| e.to_string())?;
    let (app2, id2) = (app.clone(), id.clone());
    // Output is batched: TUIs (Claude Code, spinners) write hundreds of tiny chunks a second, and every
    // emit runs script on the webview's main thread. Gather what arrives within a few ms into one emit.
    let (tx, rx) = std::sync::mpsc::channel::<String>();
    let (app3, id3) = (app.clone(), id.clone());
    std::thread::spawn(move || {
        use std::sync::mpsc::RecvTimeoutError;
        use std::time::{Duration, Instant};
        const WINDOW: Duration = Duration::from_millis(5);
        const MAX: usize = 256 * 1024;
        while let Ok(mut batch) = rx.recv() {
            let until = Instant::now() + WINDOW;
            let mut open = true;
            while batch.len() < MAX {
                match rx.recv_timeout(until.saturating_duration_since(Instant::now())) {
                    Ok(more) => batch.push_str(&more),
                    Err(RecvTimeoutError::Timeout) => break,
                    Err(RecvTimeoutError::Disconnected) => { open = false; break; }
                }
            }
            let _ = app3.emit("pty", (&id3, batch));
            if !open {
                break;
            }
        }
        if !QUITTING.load(Ordering::Relaxed) {
            let _ = app3.emit("pty-exit", &id3);
        }
    });
    std::thread::spawn(move || {
        let mut buf = [0u8; 16384];
        let mut carry: Vec<u8> = Vec::new();
        // ConPTY opens by asking where the cursor is (ESC[6n) and prints nothing until it hears back.
        // The page may not be listening yet, so Rume answers that first question itself.
        let mut asked = os::WINDOWS;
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
            let mut text = String::from_utf8_lossy(&carry[..upto]).into_owned();
            carry.drain(..upto);
            if std::mem::take(&mut asked) {
                if let Some(at) = text.find("\x1b[6n") {
                    text.replace_range(at..at + 4, "");
                    let st = app2.state::<App>();
                    for _ in 0..200 {
                        if let Some(s) = st.sessions.lock().unwrap().get_mut(&id2) {
                            let _ = s.writer.write_all(os::cursor_report(row.unwrap_or(0)).as_bytes());
                            break;
                        }
                        std::thread::sleep(std::time::Duration::from_millis(10));
                    }
                }
            }
            if !text.is_empty() && tx.send(text).is_err() {
                break;
            }
        }
        drop(tx); // the batcher flushes what is left, then reports the exit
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
    // only a submitted line needs it, and it must be taken before the shell starts running that line
    let at_prompt = cmd.is_some() && s.child.process_id().is_some_and(|sh| os::at_prompt(&*s.master, sh));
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
