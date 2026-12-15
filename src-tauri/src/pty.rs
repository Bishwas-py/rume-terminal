use super::*;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{sync_channel, Receiver, RecvTimeoutError};
use std::sync::Condvar;

pub(crate) static QUITTING: AtomicBool = AtomicBool::new(false);

const FRAME: Duration = Duration::from_millis(16);
const BATCH_MAX: usize = 128 * 1024;
const BACKLOG_HIGH: usize = 384 * 1024;
const BACKLOG_LOW: usize = 64 * 1024;
const BACKLOG_STALE: Duration = Duration::from_secs(2);

fn take_whole_chars(carry: &mut Vec<u8>) -> String {
    let upto = match std::str::from_utf8(carry) {
        Ok(_) => carry.len(),
        Err(e) if e.error_len().is_none() => e.valid_up_to(),
        Err(_) => carry.len(),
    };
    let text = String::from_utf8_lossy(&carry[..upto]).into_owned();
    carry.drain(..upto);
    text
}

fn send_per_frame(rx: Receiver<Vec<u8>>, frame: Duration, max: usize, mut send: impl FnMut(String)) {
    let mut carry = Vec::new();
    let mut last = Instant::now() - frame;
    while let Ok(first) = rx.recv() {
        carry.extend(first);
        let due = last + frame;
        loop {
            while carry.len() < max {
                let Ok(more) = rx.try_recv() else { break };
                carry.extend(more);
            }
            let now = Instant::now();
            if now >= due || carry.len() >= max {
                break;
            }
            match rx.recv_timeout(due - now) {
                Ok(more) => carry.extend(more),
                Err(RecvTimeoutError::Timeout | RecvTimeoutError::Disconnected) => break,
            }
        }
        let text = take_whole_chars(&mut carry);
        if !text.is_empty() {
            send(text);
        }
        last = Instant::now();
    }
    if !carry.is_empty() {
        send(String::from_utf8_lossy(&carry).into_owned());
    }
}

pub(crate) struct Backlog {
    bytes: Mutex<usize>,
    drained: Condvar,
    high: usize,
    low: usize,
    stale: Duration,
}

impl Backlog {
    fn new(high: usize, low: usize, stale: Duration) -> Self {
        Backlog { bytes: Mutex::new(0), drained: Condvar::new(), high, low, stale }
    }

    fn sent(&self, n: usize) {
        *self.bytes.lock().unwrap() += n;
    }

    fn parsed(&self, n: usize) {
        let mut bytes = self.bytes.lock().unwrap();
        *bytes = bytes.saturating_sub(n);
        if *bytes <= self.low {
            self.drained.notify_all();
        }
    }

    fn wait_for_room(&self) {
        let mut bytes = self.bytes.lock().unwrap();
        if *bytes <= self.high {
            return;
        }
        while *bytes > self.low {
            let (b, wait) = self.drained.wait_timeout(bytes, self.stale).unwrap();
            bytes = b;
            if wait.timed_out() {
                *bytes = 0;
            }
        }
    }
}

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
    let backlog = Arc::new(Backlog::new(BACKLOG_HIGH, BACKLOG_LOW, BACKLOG_STALE));
    let (tx, rx) = sync_channel::<Vec<u8>>(256);
    let gate = backlog.clone();
    std::thread::spawn(move || {
        let mut buf = [0u8; 16384];
        loop {
            gate.wait_for_room();
            match reader.read(&mut buf) {
                Ok(n) if n > 0 && tx.send(buf[..n].to_vec()).is_ok() => {}
                _ => break,
            }
        }
    });
    let (app2, id2, count) = (app.clone(), id.clone(), backlog.clone());
    std::thread::spawn(move || {
        send_per_frame(rx, FRAME, BATCH_MAX, |text| {
            count.sent(text.len());
            let _ = app2.emit("pty", (&id2, &text, text.len()));
        });
        if !QUITTING.load(Ordering::Relaxed) {
            let _ = app2.emit("pty-exit", &id2);
        }
    });
    st.sessions.lock().unwrap().insert(id.clone(), Session { writer, master: pair.master, child, line: String::new(), folder: folder.clone(), backlog });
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
pub(crate) fn pty_parsed(st: State<App>, id: String, bytes: usize) {
    if let Some(s) = st.sessions.lock().unwrap().get(&id) {
        s.backlog.parsed(bytes);
    }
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::sync_channel;

    #[test]
    fn a_character_split_across_reads_is_held_until_it_is_whole() {
        let euro = "€".as_bytes();
        let mut carry = b"a".to_vec();
        carry.extend_from_slice(&euro[..2]);
        assert_eq!(take_whole_chars(&mut carry), "a");
        carry.extend_from_slice(&euro[2..]);
        assert_eq!(take_whole_chars(&mut carry), "€");
        assert!(carry.is_empty());
    }

    #[test]
    fn output_waiting_together_goes_out_as_one_batch_and_a_lone_keystroke_goes_out_at_once() {
        let (tx, rx) = sync_channel(16);
        for part in ["ab", "c", "d"] {
            tx.send(part.as_bytes().to_vec()).unwrap();
        }
        let sent = Arc::new(Mutex::new(Vec::<(String, Instant)>::new()));
        let log = sent.clone();
        let pacer = std::thread::spawn(move || send_per_frame(rx, Duration::from_millis(16), 1 << 20, |text| log.lock().unwrap().push((text, Instant::now()))));
        std::thread::sleep(Duration::from_millis(100));
        let typed = Instant::now();
        tx.send(b"e".to_vec()).unwrap();
        drop(tx);
        pacer.join().unwrap();
        let sent = sent.lock().unwrap();
        assert_eq!(sent.iter().map(|(t, _)| t.as_str()).collect::<Vec<_>>(), ["abcd", "e"]);
        assert!(sent[1].1 - typed < Duration::from_millis(5));
    }

    #[test]
    fn a_full_batch_goes_out_without_waiting_for_the_frame() {
        let (tx, rx) = sync_channel(16);
        let sent = Arc::new(Mutex::new(Vec::<String>::new()));
        let log = sent.clone();
        let pacer = std::thread::spawn(move || send_per_frame(rx, Duration::from_secs(10), 4, |text| log.lock().unwrap().push(text)));
        tx.send(b"1".to_vec()).unwrap();
        std::thread::sleep(Duration::from_millis(20));
        let started = Instant::now();
        for part in ["23", "45", "6"] {
            tx.send(part.as_bytes().to_vec()).unwrap();
        }
        drop(tx);
        pacer.join().unwrap();
        assert!(started.elapsed() < Duration::from_secs(1));
        assert_eq!(sent.lock().unwrap().concat(), "123456");
    }

    #[test]
    fn reading_pauses_while_the_terminal_is_behind_and_resumes_once_it_catches_up() {
        let backlog = Arc::new(Backlog::new(100, 20, Duration::from_secs(10)));
        backlog.sent(150);
        let waiter = backlog.clone();
        let resumed = Arc::new(AtomicBool::new(false));
        let flag = resumed.clone();
        let reader = std::thread::spawn(move || {
            waiter.wait_for_room();
            flag.store(true, Ordering::SeqCst);
        });
        std::thread::sleep(Duration::from_millis(50));
        backlog.parsed(100);
        std::thread::sleep(Duration::from_millis(50));
        assert!(!resumed.load(Ordering::SeqCst));
        backlog.parsed(40);
        reader.join().unwrap();
        assert!(resumed.load(Ordering::SeqCst));
    }

    #[test]
    fn reading_resumes_when_the_window_stops_reporting_back() {
        let backlog = Backlog::new(100, 20, Duration::from_millis(50));
        backlog.sent(500);
        let started = Instant::now();
        backlog.wait_for_room();
        assert!(started.elapsed() < Duration::from_secs(1));
        backlog.sent(10);
        backlog.wait_for_room();
    }
}
