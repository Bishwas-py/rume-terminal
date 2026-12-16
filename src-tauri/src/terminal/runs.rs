use crate::agents::tabs::procs;
use crate::clock::now;
use crate::os::{self, Slash};
use crate::paths::{home, or_home};
use crate::state::App;
use crate::storage::run_log::{change_past, past_state, Past};
use crate::short_text::one_line;
use crate::storage::saved::data_file;
use crate::system::process::{off_main, stdout};
use crate::system::programs::in_shell;
use crate::terminal::steps::{marked, step_outputs, steps_of, unmarked, Step};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};

pub(crate) struct Run {
    pub(crate) view: RunView,
    pub(crate) child: std::process::Child,
}

impl Run {
    fn is_live(&mut self) -> bool {
        matches!(self.child.try_wait(), Ok(None))
    }
}

fn last_lines(text: &str, n: usize) -> String {
    text.lines().rev().take(n).collect::<Vec<_>>().into_iter().rev().collect::<Vec<_>>().join("\n")
}

fn outcome(ok: bool) -> &'static str {
    if ok { "ok" } else { "failed" }
}

#[derive(Serialize, Clone)]
pub(crate) struct RunView {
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
pub(crate) struct RunOut {
    run: RunView,
    already: bool,
    done: bool,
    ok: bool,
    output: String,
    steps: Vec<Step>,
}

#[tauri::command]
pub(crate) async fn running_commands(st: State<'_, App>) -> Result<Vec<RunView>, ()> {
    let live: Vec<(RunView, u32)> = st.runs.lock().unwrap().values_mut()
        .filter_map(|r| r.is_live().then(|| (r.view.clone(), r.child.id()))).collect();
    let mut list = off_main(move || {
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

#[tauri::command]
pub(crate) fn stop_run(app: AppHandle, st: State<'_, App>, key: String) {
    if let Some(mut r) = st.runs.lock().unwrap().remove(&key) {
        os::stop_tree(r.child.id());
        let _ = r.child.wait();
        past_state(&app, &r.view.id, "stopped");
    }
}

#[tauri::command]
pub(crate) async fn run_command(app: AppHandle, cmd: String, title: String, folder: String) -> Result<RunOut, String> {
    let folder = or_home(folder);
    let key = run_key(&folder, &cmd);
    let steps = if os::WINDOWS { vec![cmd.as_str()] } else { steps_of(&cmd) };
    let view = {
        let st = app.state::<App>();
        let mut runs = st.runs.lock().unwrap();
        if let Some(r) = runs.get_mut(&key).and_then(|r| r.is_live().then_some(r)) {
            return Ok(RunOut { run: r.view.clone(), already: true, done: false, ok: true, output: String::new(), steps: Vec::new() });
        }
        let dir = data_file(&app, "runs");
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let at = now();
        let id = format!("r{at}");
        let log = dir.join(format!("{id}.log"));
        let out = std::fs::File::create(&log).map_err(|e| e.to_string())?;
        let err = out.try_clone().map_err(|e| e.to_string())?;
        let child = os::own_group(in_shell(&marked(&steps)).current_dir(&folder))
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
    let status = off_main(move || {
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
    .await?;
    if let Some(ok) = status {
        past_state(&app, &view.id, outcome(ok));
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
                past_state(&app2, &done.id, outcome(s.success()));
                let _ = app2.emit("run-done", (&done, s.success()));
                return;
            }
        });
    }
    let text = std::fs::read_to_string(&view.log).unwrap_or_default();
    let output = last_lines(&unmarked(&text), 12);
    let steps = if status.is_some() { step_outputs(&steps, &text, |t| last_lines(t, 12)) } else { Vec::new() };
    Ok(RunOut { run: view, already: false, done: status.is_some(), ok: status.unwrap_or(true), output, steps })
}

pub fn run_key(folder: &str, cmd: &str) -> String {
    format!("{} :: {}", folder.trim_end_matches('/'), one_line(cmd))
}

pub fn live_line(log_tail: &str, lsof: &str, home: &str, is_dir: impl Fn(&str) -> bool) -> String {
    if let Some(l) = unmarked(log_tail).lines().rev().map(str::trim).find(|l| !l.is_empty()) {
        return l.chars().take(160).collect();
    }
    lsof.lines().filter_map(|l| l.strip_prefix('n')).filter(|p| (p.starts_with('/') || p.get(1..3) == Some(":/")) && !p.starts_with("/dev") && is_dir(p)).last()
        .map(|p| format!("in {}", if p == home { "~".into() } else { p.strip_prefix(&format!("{home}/")).map_or(p.to_string(), |r| format!("~/{r}")) }))
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_finished_run_shows_its_last_lines_in_order() {
        assert_eq!(last_lines("a\nb\nc\nd\n", 2), "c\nd");
        assert_eq!(last_lines("only", 12), "only");
        assert_eq!(last_lines("", 12), "");
    }

    #[test]
    fn a_finished_run_is_logged_ok_or_failed() {
        assert_eq!(outcome(true), "ok");
        assert_eq!(outcome(false), "failed");
    }

    #[cfg(unix)]
    #[test]
    fn a_run_is_live_until_its_process_ends() {
        let view = RunView { id: "r1".into(), key: String::new(), title: String::new(), cmd: String::new(), folder: String::new(), at: 0, log: String::new(), doing: String::new() };
        let mut run = Run { view, child: std::process::Command::new("sleep").arg("5").spawn().unwrap() };
        assert!(run.is_live());
        run.child.kill().unwrap();
        run.child.wait().unwrap();
        assert!(!run.is_live());
    }

    #[test]
    fn a_running_job_shows_its_last_line_or_the_folder_it_is_in() {
        let dir = |p: &str| p.starts_with("/u/Library") || p == "/u";
        assert_eq!(live_line("cloning…\n42%\n\n", "", "/u", dir), "42%");
        assert_eq!(live_line("step one\n\u{1e}\n", "", "/u", dir), "step one");
        assert_eq!(live_line("", "p12\nn/u\nn/dev/null\nn/u/Library/Caches/x.db\nn/u/Library/Caches", "/u", dir), "in ~/Library/Caches");
        assert_eq!(live_line("", "p12\nn/dev/null", "/u", dir), "");
        assert_eq!(live_line("", "n/u2", "/u", |_| true), "in /u2");
        assert_eq!(live_line("", "nC:/Users/me/proj", "C:/Users/me", |_| true), "in ~/proj");
        assert_eq!(live_line(&"y".repeat(500), "", "/u", dir).chars().count(), 160);
    }

    #[test]
    fn same_command_in_same_folder_shares_one_key() {
        assert_eq!(run_key("/p/app", "npm  run   dev "), run_key("/p/app", "npm run dev"));
        assert_eq!(run_key("/p/app/", "git push"), run_key("/p/app", "git push"));
        assert_ne!(run_key("/p/app", "npm run dev"), run_key("/p/web", "npm run dev"));
        assert_ne!(run_key("/p/app", "npm run dev"), run_key("/p/app", "npm run build"));
    }
}
