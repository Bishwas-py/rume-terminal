use crate::agents::tabs::{procs, run_label};
use crate::os;
use crate::state::App;
use crate::system::process::{parse_lsof_files, stdout, Proc};
use serde::Serialize;
use std::collections::HashMap;
use tauri::State;

#[tauri::command]
pub(crate) async fn folder_tasks(st: State<'_, App>, folder: String, ai: String) -> Result<Vec<Task>, String> {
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
            t.name = run_label(&t.cmd, t.secs, &ai, &folder);
        }
        tasks
    })
    .await
    .map_err(|e| e.to_string())
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Task {
    pub pid: u32,
    pub cmd: String,
    pub name: String,
    pub secs: u64,
    pub ports: Vec<u16>,
    pub log: Option<String>,
    pub tab: String,
    pub by: String,
}

pub fn prog(cmd: &str) -> &str {
    let mut it = cmd.split_whitespace();
    let first = it.next().unwrap_or("").rsplit('/').next().unwrap_or("").trim_start_matches('-');
    if first == "node" { it.next().and_then(|s| s.rsplit('/').next()).unwrap_or(first) } else { first }
}

pub(crate) const SHELLS: &[&str] =&["sh", "bash", "zsh", "dash", "fish"];

const INTERPRETERS: &[&str] = &["python", "node", "bun", "deno", "ruby", "perl", "php", "sh", "bash", "zsh", "dash", "fish"];

pub fn run_name(cmd: &str) -> String {
    let mut words = cmd.split_whitespace();
    let first = words.next().unwrap_or("").rsplit('/').next().unwrap_or("").trim_start_matches('-');
    let interpreter = INTERPRETERS.contains(&first.to_lowercase().trim_end_matches(|c: char| c.is_ascii_digit() || c == '.'));
    let prog = if interpreter { first.to_lowercase() } else { first.to_string() };
    let args: Vec<&str> = words.collect();
    if interpreter && args.iter().any(|a| matches!(*a, "-c" | "-e" | "--eval" | "-p" | "--print")) {
        return prog;
    }
    let (mut what, mut flag_value, mut run_skipped) = (Vec::new(), false, false);
    for a in args {
        if a.starts_with('-') || a.contains('=') {
            if !what.is_empty() {
                break;
            }
            flag_value = a.starts_with('-') && !a.contains('=');
            continue;
        }
        if std::mem::take(&mut flag_value) && !a.contains(['.', '/', '@']) {
            continue;
        }
        if interpreter && what.is_empty() && a == "run" && !std::mem::replace(&mut run_skipped, true) {
            continue;
        }
        what.push(a.rsplit('/').next().unwrap_or(a));
        if what.len() == 2 {
            break;
        }
    }
    let name = match (interpreter, what.is_empty()) {
        (_, true) => prog.to_string(),
        (true, false) => what.join(" "),
        (false, false) => format!("{prog} {}", what.join(" ")),
    };
    if name.chars().count() > 28 { format!("{}…", name.chars().take(27).collect::<String>()) } else { name }
}

pub fn ai_name(reply: &str) -> Option<String> {
    let line = reply.trim().lines().next()?.trim();
    let line = line.split_once(':').map_or(line, |(_, rest)| rest);
    let name = line.trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase();
    let generic = ["program", "process", "command", "terminal", "shell", "unknown"].contains(&name.as_str());
    (!name.is_empty() && !generic && name.split_whitespace().count() <= 4 && name.chars().count() <= 28).then_some(name)
}

fn short_cmd(cmd: &str) -> String {
    match cmd.split_once(' ') {
        Some((first, rest)) => format!("{} {rest}", first.rsplit('/').next().unwrap_or(first)),
        None => cmd.rsplit('/').next().unwrap_or(cmd).to_string(),
    }
}

pub fn find_tasks(procs: &[Proc], shells: &[(u32, String)], stdout: &HashMap<u32, String>, listen: &HashMap<u32, Vec<u16>>) -> Vec<Task> {
    let mut kids: HashMap<u32, Vec<&Proc>> = HashMap::new();
    for p in procs {
        kids.entry(p.ppid).or_default().push(p);
    }
    let ports_under = |pid: u32| {
        let (mut ports, mut stack) = (Vec::new(), vec![pid]);
        while let Some(p) = stack.pop() {
            ports.extend(listen.get(&p).into_iter().flatten());
            stack.extend(kids.get(&p).into_iter().flatten().map(|c| c.pid));
        }
        ports.sort();
        ports.dedup();
        ports
    };
    let task = |p: &Proc, log: Option<String>, tab: &str, by: &str| Task {
        pid: p.pid, cmd: short_cmd(&p.cmd), name: run_name(&p.cmd), secs: p.secs, ports: ports_under(p.pid), log, tab: tab.into(), by: by.into(),
    };
    let mut out = Vec::new();
    for (shell, tab) in shells {
        for top in kids.get(shell).into_iter().flatten() {
            let Some(name) = crate::agents::registry::of_cmd(&top.cmd).map(|h| h.bin) else {
                if !SHELLS.contains(&prog(&top.cmd)) {
                    out.push(task(top, None, tab, ""));
                }
                continue;
            };
            let mut stack: Vec<&Proc> = kids.get(&top.pid).into_iter().flatten().copied().collect();
            while let Some(p) = stack.pop() {
                match stdout.get(&p.pid) {
                    Some(f) if !SHELLS.contains(&prog(&p.cmd)) => out.push(task(p, Some(f.clone()), tab, name)),
                    _ => stack.extend(kids.get(&p.pid).into_iter().flatten().copied()),
                }
            }
        }
    }
    out.sort_by_key(|t| t.pid);
    out
}

#[cfg(test)]
mod tests {
    use super::*;


    #[test]
    fn a_running_program_is_named_by_what_it_runs_not_by_its_interpreter_or_path() {
        assert_eq!(run_name("/usr/bin/python3 -u server.py --port 80"), "server.py");
        assert_eq!(run_name("python3 manage.py runserver 0.0.0.0:8000"), "manage.py runserver");
        assert_eq!(run_name("python3 -m http.server 8000"), "http.server 8000");
        assert_eq!(run_name("/Library/Frameworks/Python.framework/Versions/3.12/bin/python3.12 -c import time"), "python3.12");
        assert_eq!(run_name("python3"), "python3");
        assert_eq!(run_name("node /app/node_modules/.bin/vite --host"), "vite");
        assert_eq!(run_name("node -e setTimeout(()=>{},3000)"), "node");
        assert_eq!(run_name("bun run dev"), "dev");
        assert_eq!(run_name("npm run dev"), "npm run dev");
        assert_eq!(run_name("cargo run --release"), "cargo run");
        assert_eq!(run_name("vim /home/sam/notes/todo.md"), "vim todo.md");
        assert_eq!(run_name("ssh sam@globex.dev"), "ssh sam@globex.dev");
        assert_eq!(run_name("-zsh"), "zsh");
        assert_eq!(run_name("/Library/Developer/CommandLineTools/Python3.framework/Versions/3.9/Resources/Python.app/Contents/MacOS/Python -u -c import time;"), "python");
        assert_eq!(run_name("/Applications/Xcode.app/Contents/MacOS/Python manage.py runserver"), "manage.py runserver");
        assert_eq!(run_name("vim -u NONE notes.md"), "vim notes.md");
        assert_eq!(run_name("python3 -X dev server.py"), "server.py");
        assert_eq!(run_name("ssh -p 22 sam@globex.dev"), "ssh sam@globex.dev");
        assert!(run_name(&format!("tail -f {}", "x".repeat(80))).chars().count() <= 28);
    }

    #[test]
    fn only_a_short_plain_name_from_the_ai_is_kept() {
        assert_eq!(ai_name("dev server").as_deref(), Some("dev server"));
        assert_eq!(ai_name("  \"Test Watcher.\"\n").as_deref(), Some("test watcher"));
        assert_eq!(ai_name("Name: db migration").as_deref(), Some("db migration"));
        assert_eq!(ai_name("This process appears to be a long running web server for the app"), None);
        assert_eq!(ai_name(""), None);
        assert_eq!(ai_name("Program"), None);
        assert_eq!(ai_name("process."), None);
    }

    #[test]
    fn tasks_are_background_jobs_and_tab_commands_not_agents_or_wrappers() {
        let p = |pid, ppid, cmd: &str| Proc { pid, ppid, tpgid: 0, secs: 60, cmd: cmd.into() };
        let procs = vec![
            p(1, 0, "/bin/zsh -l"), p(2, 1, "claude --dangerously-skip-permissions"),
            p(3, 2, "node /x/mcp-server.js"),
            p(4, 2, "/bin/zsh -c source snap && eval 'npm run dev'"), p(5, 4, "npm run dev"), p(6, 5, "node /p/node_modules/.bin/vite"),
            p(7, 2, "/bin/zsh -c git status"),
            p(10, 0, "/bin/zsh -l"), p(11, 10, "/usr/local/bin/python3 serve.py"),
            p(20, 0, "/bin/zsh -l"),
        ];
        let files = HashMap::from([(4, "/t/a.output".to_string()), (5, "/t/a.output".to_string()), (6, "/t/a.output".to_string())]);
        let ports = HashMap::from([(6, vec![5173]), (3, vec![9999])]);
        let shells = vec![(1, "tab1".to_string()), (10, "tab2".to_string()), (20, "tab3".to_string())];
        let t = find_tasks(&procs, &shells, &files, &ports);
        assert_eq!(t, vec![
            Task { pid: 5, cmd: "npm run dev".into(), name: "npm run dev".into(), secs: 60, ports: vec![5173], log: Some("/t/a.output".into()), tab: "tab1".into(), by: "claude".into() },
            Task { pid: 11, cmd: "python3 serve.py".into(), name: "serve.py".into(), secs: 60, ports: vec![], log: None, tab: "tab2".into(), by: String::new() },
        ]);
    }

    #[test]
    fn an_agent_installed_with_npm_is_an_agent_not_a_task() {
        let p = |pid, ppid, cmd: &str| Proc { pid, ppid, tpgid: 0, secs: 60, cmd: cmd.into() };
        let procs = vec![
            p(1, 0, "bash --rcfile x"),
            p(2, 1, "C:/nodejs/node C:/Users/me/AppData/Roaming/npm/node_modules/@anthropic-ai/claude-code/cli.js"),
            p(3, 2, "npm run dev"),
        ];
        let files = HashMap::from([(3, "C:/t/a.output".to_string())]);
        let t = find_tasks(&procs, &[(1, "tab1".to_string())], &files, &HashMap::new());
        assert_eq!(t.iter().map(|t| (t.pid, t.by.as_str())).collect::<Vec<_>>(), vec![(3, "claude")]);
    }

}
