use crate::agents::sessions::kept_sessions;
use crate::clock::{now, MINUTE_MS};
use crate::os::{is_abs, slash, Slash};
use crate::paths::{dir_entries, expand, home};
use crate::projects::detect::first_folders;
use crate::projects::tooling::project_hints;
use crate::state::App;
use crate::storage::activity::{activity_path, Event};
use crate::storage::saved::change_saved;
use crate::system::programs::shell_name;
use serde::Serialize;
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Emitter, Manager};

#[derive(Serialize, Clone)]
struct Step {
    label: String,
    detail: String,
}

#[tauri::command]
pub(crate) async fn index(app: AppHandle) -> Result<(), String> {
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
    spread_untimed(&mut cmds, now());
    step("reading your history", format!("{n} commands"));
    let st = app.state::<App>();
    let mut known: Vec<PathBuf> = st.prompts.lock().unwrap().iter().map(|p| PathBuf::from(&p.folder)).collect();
    known.sort();
    known.dedup();
    let parents: Vec<PathBuf> = known.iter().filter_map(|k| k.parent().map(Path::to_path_buf)).collect();
    for p in parents {
        known.extend(dir_entries(&p).map(|e| e.path()).filter(|p| p.is_dir()));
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
    change_saved(&app, |s| {
        if !s.indexed && s.folders.len() < 3 {
            let chats: Vec<(String, u64)> = st.prompts.lock().unwrap().iter().map(|p| (p.folder.clone(), p.at))
                .chain(kept_sessions(&st).into_values().map(|k| (k.folder, k.at))).collect();
            let more: Vec<String> = first_folders(&st.events.lock().unwrap(), &chats, &h, 3 + s.folders.len())
                .into_iter().filter(|p| !s.folders.contains(p) && !s.hidden.contains(p)).take(3 - s.folders.len()).collect();
            s.folders.extend(more);
        }
        s.indexed = true;
    })?;
    step("ranking", "done".into());
    Ok(())
}

pub fn parse_shell_history(text: &str) -> Vec<(u64, String)> {
    let mut out = Vec::new();
    let mut stamp = 0u64;
    let mut lines = text.lines().peekable();
    let mut push = |at: u64, cmd: String| {
        if !cmd.trim().is_empty() {
            out.push((at, cmd));
        }
    };
    while let Some(line) = lines.next() {
        let (at, mut cmd) = if let Some((meta, cmd)) = line.strip_prefix(": ").and_then(|r| r.split_once(';')) {
            (meta.split(':').next().and_then(|t| t.trim().parse::<u64>().ok()).unwrap_or(0) * 1000, cmd.to_string())
        } else if let Some(ts) = line.strip_prefix('#').and_then(|t| t.trim().parse::<u64>().ok()) {
            stamp = ts * 1000;
            continue;
        } else if let Some(cmd) = line.strip_prefix("- cmd: ") {
            let when = lines.peek().and_then(|n| n.trim().strip_prefix("when: ")).and_then(|w| w.parse::<u64>().ok());
            if when.is_some() {
                lines.next();
            }
            (when.unwrap_or(0) * 1000, cmd.to_string())
        } else if line.starts_with("  ") {
            continue;
        } else {
            (std::mem::take(&mut stamp), line.to_string())
        };
        while cmd.ends_with('\\') {
            let Some(next) = lines.next() else { break };
            cmd.push('\n');
            cmd.push_str(next);
        }
        push(at, cmd);
    }
    out
}

fn spread_untimed(cmds: &mut [(u64, String)], now: u64) {
    let start = now.saturating_sub(cmds.len() as u64 * MINUTE_MS);
    for (i, c) in cmds.iter_mut().enumerate() {
        if c.0 == 0 {
            c.0 = start + i as u64 * MINUTE_MS;
        }
    }
}

fn normalize(p: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for c in p.components() {
        match c {
            std::path::Component::ParentDir => {
                out.pop();
            }
            std::path::Component::CurDir => {}
            c => out.push(c),
        }
    }
    out
}

// ponytail: plain zsh history has no folders, so cd lines are replayed; a folder it cannot place stays global.
pub fn replay(cmds: &[(u64, String)], home: &Path, known: &[PathBuf]) -> Vec<Event> {
    let (mut cwd, mut prev): (Option<PathBuf>, Option<PathBuf>) = (None, None);
    let mut last_at = 0u64;
    let mut out = Vec::new();
    for (at, cmd) in cmds {
        if *at > 0 && last_at > 0 && at.saturating_sub(last_at) > 30 * MINUTE_MS {
            (cwd, prev) = (None, None);
        }
        if *at > 0 {
            last_at = *at;
        }
        for seg in cmd.split("&&").flat_map(|s| s.split(';')).map(str::trim).filter(|s| !s.is_empty()) {
            let Some(arg) = ["cd", "Set-Location", "sl"].iter().find_map(|c| if seg == *c { Some("") } else { seg.strip_prefix(&format!("{c} ")) }) else {
                let folder = cwd.as_ref().map(|p| p.slash()).unwrap_or_default();
                out.push(Event { at: *at, folder, cmd: Some(seg.to_string()) });
                continue;
            };
            let t = arg.trim().trim_matches(|c| c == '"' || c == '\'').trim_end_matches(['/', '\\']);
            let by_name = || {
                let name = Path::new(t).file_name();
                known.iter().find(|k| name.is_some() && k.file_name() == name).cloned()
            };
            let next = match t {
                "" => Some(home.to_path_buf()),
                "-" => prev.clone(),
                t if t == "~" || t.starts_with("~/") => Some(expand(t, home)),
                t if is_abs(t) => Some(PathBuf::from(slash(t))),
                t => cwd.iter().chain([&home.to_path_buf()]).map(|c| normalize(&c.join(t))).find(|p| p.is_dir()).or_else(by_name),
            };
            prev = cwd.take();
            cwd = next.map(|p| normalize(&p)).filter(|p| p.is_dir());
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn a_path_is_normalized_without_touching_the_disk() {
        assert_eq!(normalize(Path::new("/u/a/./b/../c")), PathBuf::from("/u/a/c"));
        assert_eq!(normalize(Path::new("/u/../../x")), PathBuf::from("/x"));
        assert_eq!(normalize(Path::new("a/b/..")), PathBuf::from("a"));
    }

    #[test]
    fn shell_history_reads_zsh_bash_and_fish_formats() {
        let zsh = ": 1700000000:0;git status\n: 1700000060:0;echo one \\\ntwo\nls\n";
        assert_eq!(
            parse_shell_history(zsh),
            vec![(1_700_000_000_000, "git status".into()), (1_700_000_060_000, "echo one \\\ntwo".into()), (0, "ls".into())]
        );
        assert_eq!(parse_shell_history("#1700000000\nmake\n"), vec![(1_700_000_000_000, "make".into())]);
        assert_eq!(parse_shell_history("- cmd: cargo test\n  when: 1700000000\n"), vec![(1_700_000_000_000, "cargo test".into())]);
    }

    #[test]
    fn untimed_commands_are_spread_one_minute_apart_ending_now() {
        let mut cmds = vec![(0, "a".to_string()), (5, "b".to_string()), (0, "c".to_string())];
        spread_untimed(&mut cmds, 10 * MINUTE_MS);
        assert_eq!(cmds, [(7 * MINUTE_MS, "a".to_string()), (5, "b".to_string()), (9 * MINUTE_MS, "c".to_string())]);
    }

    #[test]
    fn replay_follows_cd_and_resolves_relative_names_against_known_projects() {
        let d = tempfile::tempdir().unwrap();
        let home = d.path().canonicalize().unwrap();
        let (game, site) = (home.join("Projects/game"), home.join("Projects/site"));
        fs::create_dir_all(&game).unwrap();
        fs::create_dir_all(&site).unwrap();
        let known = vec![game.clone(), site.clone()];
        let c = |s: &str| (5u64, s.to_string());
        let e = replay(
            &[c("claude"), c("cd ../game"), c("bun dev"), c("cd ~/Projects/site && bun run build"), c("cd .."), c("ls"), c("cd -"), c("git status"), c("cd Projects/game"), c("make"), c("cd nowhere"), c("pwd")],
            &home,
            &known,
        );
        let s = |p: &Path| crate::os::slash(p.to_string_lossy().trim_start_matches(r"\\?\"));
        let got: Vec<(String, &str)> = e.iter().map(|e| (e.folder.clone(), e.cmd.as_deref().unwrap())).collect();
        assert_eq!(
            got,
            [
                (String::new(), "claude"),
                (s(&game), "bun dev"),
                (s(&site), "bun run build"),
                (s(&home.join("Projects")), "ls"),
                (s(&site), "git status"),
                (s(&game), "make"),
                (String::new(), "pwd"),
            ]
        );
    }

    #[test]
    fn replay_forgets_the_folder_after_a_long_gap() {
        let d = tempfile::tempdir().unwrap();
        let a = d.path().to_string_lossy().into_owned();
        let e = replay(&[(1, format!("cd {a}")), (2, "make".into()), (2 + crate::clock::HOUR_MS, "make".into())], Path::new("/u"), &[]);
        assert_eq!(e[0].folder, crate::os::slash(&a));
        assert_eq!(e[1].folder, "");
    }

}
