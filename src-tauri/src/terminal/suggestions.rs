use crate::clock::{now, DAY_MS};
use crate::git::git;
use crate::os::is_abs;
use crate::projects::tooling::project_hints;
use crate::secrets::has_creds;
use crate::short_text::one_line;
use crate::state::{tab_folder, App};
use crate::storage::activity::Event;
use serde::Serialize;
use std::path::Path;
use tauri::State;

#[derive(Serialize)]
pub(crate) struct Pick {
    cmd: String,
    why: String,
}

fn hint_reason(cmd: &str) -> &'static str {
    match cmd.split(' ').next() {
        Some("cargo") => "Cargo.toml",
        Some("make") => "Makefile",
        Some("docker") => "compose file",
        Some("git") => "git repo",
        _ => "package.json",
    }
}

pub(crate) fn picks_for(st: &App, folder: &str, prev: Option<&str>) -> Vec<Pick> {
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
            picks.push(Pick { why: hint_reason(&cmd).into(), cmd });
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
pub(crate) fn suggest_now(st: State<App>, id: String) -> Vec<Pick> {
    let folder = tab_folder(&st, &id);
    let prev = st.last_cmd.lock().unwrap().get(&folder).cloned();
    picks_for(&st, &folder, prev.as_deref())
}

const NOISE: &[&str] =&["ls", "ll", "la", "clear", "pwd", "exit", "cd", "q", "y", "n"];

// ponytail: counts with a 14 day half-life and a bonus for the same context; a model only if this stops guessing well.
fn is_id(w: &str) -> bool {
    let w = w.trim_matches(|c: char| !c.is_ascii_alphanumeric());
    let parts: Vec<&str> = w.split('-').collect();
    parts.iter().map(|p| p.len()).eq([8, 4, 4, 4, 12]) && parts.iter().all(|p| p.chars().all(|c| c.is_ascii_hexdigit()))
}

const RISKY: &[&str] = &["rm", "sudo", "kill", "pkill", "killall", "dd", "mkfs", "shutdown", "reboot"];

pub fn needs_ok(cmd: &str) -> bool {
    cmd.contains("reset --hard")
        || cmd.split(|c| matches!(c, '&' | ';' | '|' | '\n')).any(|part| {
            let words: Vec<&str> = part.split_whitespace().collect();
            let first = words.first().copied().unwrap_or("");
            RISKY.contains(&first)
                || (first == "xargs" && words.get(1).is_some_and(|w| RISKY.contains(w)))
                || (part.trim_start().starts_with("git push") && words.iter().any(|w| *w == "-f" || w.starts_with("--force")))
        })
}

fn worth(c: &str, folder: &str) -> bool {
    let first = c.split_whitespace().next().unwrap_or("");
    let elsewhere = |w: &str| {
        let w = w.trim_matches(|ch| ch == '"' || ch == '\'');
        w.starts_with("~/") || (is_abs(w) && !w.starts_with(&format!("{folder}/")))
    };
    !NOISE.contains(&c)
        && c.len() <= 100
        && first != "echo"
        && !c.contains(".env")
        && !c.split_whitespace().any(elsewhere)
        && !c.starts_with("cd ")
        && !RISKY.contains(&first)
        && !c.contains("reset --hard")
        && !(c.starts_with("git push") && (c.contains(" -f") || c.contains("--force")))
        && !c.split_whitespace().any(|w| is_id(w) || has_creds(w))
}

pub fn suggest(events: &[Event], folder: &str, prev: Option<&str>, now: u64, limit: usize) -> Vec<String> {
    let prev = prev.map(one_line);
    let rank = |own: bool| {
        let mut score: std::collections::HashMap<String, (f64, u32)> = std::collections::HashMap::new();
        let mut before: std::collections::HashMap<&str, Option<String>> = std::collections::HashMap::new();
        for e in events {
            let c = e.cmd.as_deref().map(one_line);
            let last = before.insert(e.folder.as_str(), c.clone());
            let Some(c) = c else { continue };
            if (e.folder == folder) != own || !worth(&c, &e.folder) {
                continue;
            }
            let fits = match &prev {
                None => matches!(last, None | Some(None)),
                Some(p) => last.as_ref().and_then(|l| l.as_deref()) == Some(p.as_str()),
            };
            let age = now.saturating_sub(e.at) as f64 / DAY_MS as f64;
            let s = score.entry(c).or_default();
            s.0 += 0.5f64.powf(age / 14.0) * if fits { 4.0 } else { 1.0 };
            s.1 += 1;
        }
        let mut list: Vec<(String, f64)> = score.into_iter().filter(|(_, (_, n))| *n >= 2).map(|(c, (s, _))| (c, s)).collect();
        list.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
        list.into_iter().take(limit).map(|(c, _)| c).collect::<Vec<_>>()
    };
    let own = rank(true);
    if own.is_empty() { rank(false) } else { own }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agents::sessions::parse_history;

    #[test]
    fn a_project_hint_says_which_file_it_came_from() {
        assert_eq!(hint_reason("cargo test"), "Cargo.toml");
        assert_eq!(hint_reason("make build"), "Makefile");
        assert_eq!(hint_reason("docker compose up"), "compose file");
        assert_eq!(hint_reason("git status"), "git repo");
        assert_eq!(hint_reason("bun run dev"), "package.json");
    }

    #[test]
    fn an_id_is_a_uuid_even_inside_quotes() {
        assert!(is_id("3f2a9c1d-0a1b-4c2d-8e9f-001122334455"));
        assert!(is_id("'3F2A9C1D-0A1B-4C2D-8E9F-001122334455',"));
        assert!(!is_id("3f2a9c1d-0a1b-4c2d-8e9f"));
        assert!(!is_id("zzzzzzzz-0a1b-4c2d-8e9f-001122334455"));
    }

    #[test]
    fn a_command_is_worth_suggesting_only_when_it_is_safe_and_repeatable() {
        assert!(worth("npm run dev", "/p"));
        assert!(worth("cat /p/src/a.ts", "/p"));
        for c in ["ls", "echo hi", "cat .env", "cat ~/notes", "cat /etc/hosts", "cd app", "rm -rf x", "git reset --hard", "git push -f", "git push --force origin",
            "claude --resume 3f2a9c1d-0a1b-4c2d-8e9f-001122334455", "TOKEN=abc npm start", &"x".repeat(101)] {
            assert!(!worth(c, "/p"), "{c}");
        }
    }
    use crate::projects::tooling::project_hints;
    use crate::shell_history::{parse_shell_history, replay};
    use std::fs;
    use std::path::{Path, PathBuf};

    #[test]
    fn only_destructive_commands_wait_for_a_second_enter() {
        for ok in ["git push", "open -a 'Some App'", "cd /p/app && npm run dev", "gh repo clone a/b", "OPEN /p/game"] {
            assert!(!needs_ok(ok), "{ok}");
        }
        for risky in ["rm -rf dist", "cd /p && rm -r x", "git push --force", "git push -f origin main", "git reset --hard", "npm i; sudo make install", "ls | xargs rm", "killall node"] {
            assert!(needs_ok(risky), "{risky}");
        }
    }

    #[test]
    #[ignore]
    fn audit_real_suggestions() {
        let home = dirs::home_dir().unwrap();
        let (recent, prompts) = parse_history(&fs::read_to_string(home.join(".claude/history.jsonl")).unwrap_or_default());
        let cmds = parse_shell_history(&String::from_utf8_lossy(&fs::read(home.join(".zsh_history")).unwrap_or_default()));
        let cmds: Vec<(u64, String)> = cmds.into_iter().enumerate().map(|(i, (_, c))| (1_000_000 + i as u64 * crate::clock::MINUTE_MS, c)).collect();
        let mut known: Vec<PathBuf> = prompts.iter().map(|p| PathBuf::from(&p.folder)).collect();
        known.sort();
        known.dedup();
        let events = replay(&cmds, &home, &known);
        let now = 1_000_000 + cmds.len() as u64 * crate::clock::MINUTE_MS;
        for r in recent.iter().take(24) {
            let mut got = suggest(&events, &r.path, None, now, 4);
            for h in project_hints(Path::new(&r.path)) {
                if got.len() < 4 && !got.contains(&h) {
                    got.push(h);
                }
            }
            println!("{}\n    {}", r.path, got.join("\n    "));
        }
    }

    fn ev(at: u64, folder: &str, cmd: Option<&str>) -> Event {
        Event { at, folder: folder.into(), cmd: cmd.map(String::from) }
    }

    use crate::clock::DAY_MS as DAY;

    #[test]
    fn suggest_puts_what_usually_starts_a_session_here_first() {
        let e = vec![
            ev(1, "/a", None), ev(2, "/a", Some("claude --resume")), ev(3, "/a", Some("bun run dev")),
            ev(4, "/a", Some("bun run dev")), ev(5, "/a", None), ev(6, "/a", Some("claude --resume")),
            ev(7, "/a", Some("bun run dev")), ev(8, "/b", Some("make")),
        ];
        let s = suggest(&e, "/a", None, 10, 3);
        assert_eq!(s[0], "claude --resume");
        assert!(s.contains(&"bun run dev".to_string()));
        assert!(!s.contains(&"make".to_string()));
    }

    #[test]
    fn suggest_skips_one_off_session_ids() {
        let e = |cmd: &str| Event { at: 1, folder: "/p".into(), cmd: Some(cmd.into()) };
        let events = [e("claude --resume ecf3555e-9013-4db1-91a9-d0d2c07a1b2c"), e("claude --resume ecf3555e-9013-4db1-91a9-d0d2c07a1b2c\\"), e("claude --resume"), e("claude --resume")];
        let events: Vec<Event> = events.into_iter().chain([e("claude --resume ecf3555e-9013-4db1-91a9-d0d2c07a1b2c")]).collect();
        assert_eq!(suggest(&events, "/p", None, 1, 4), ["claude --resume"]);
    }

    #[test]
    fn suggest_never_offers_destructive_secret_or_one_off_commands() {
        let e = |cmd: &str| Event { at: 1, folder: "/p".into(), cmd: Some(cmd.into()) };
        let twice = [
            "rm -rf build", "sudo rm -rf /x", "pkill -f Chrome", "kill 12", "git reset --hard", "git push -f",
            "DATABASE_URL=postgresql://u:secret@localhost/db npm run dev", "OPENAI_API_KEY=sk-1 node x.js", "npm  run   dev",
            "open ~/Projects/other/renders/preview.png", "cat /private/tmp/s/scratchpad/clock-check.sh", "grep TOKEN .env | pbcopy",
            "echo second tab", "slack create --template slack-samples/bolt-js-starter-template --app A0000000000 --name \"Demo App\" --team T0000",
            "ls /p/dist",
        ];
        let mut events: Vec<Event> = twice.iter().flat_map(|c| [e(c), e(c)]).collect();
        events.push(e("open ~/one/off.png"));
        assert_eq!(suggest(&events, "/p", None, 1, 20), ["ls /p/dist", "npm run dev"]);
    }

    #[test]
    fn suggest_follows_the_previous_command() {
        let e = vec![
            ev(1, "/a", Some("git pull")), ev(2, "/a", Some("bun install")), ev(3, "/a", Some("git status")),
            ev(4, "/a", Some("git status")), ev(5, "/a", Some("git pull")), ev(6, "/a", Some("bun install")),
        ];
        assert_eq!(suggest(&e, "/a", Some("git pull"), 10, 3)[0], "bun install");
    }

    #[test]
    fn suggest_forgets_slowly_skips_noise_and_borrows_from_other_folders() {
        let e = vec![
            ev(0, "/a", Some("old thing")), ev(0, "/a", Some("old thing")), ev(0, "/a", Some("old thing")),
            ev(90 * DAY, "/a", Some("new thing")), ev(90 * DAY, "/a", Some("new thing")), ev(90 * DAY, "/a", Some("ls")), ev(90 * DAY, "/a", Some("clear")),
            ev(90 * DAY, "/b", Some("claude")), ev(90 * DAY, "/b", Some("claude")),
        ];
        let s = suggest(&e, "/a", None, 90 * DAY, 3);
        assert_eq!(s[0], "new thing");
        assert!(!s.iter().any(|c| c == "ls" || c == "clear"));
        assert_eq!(suggest(&e, "/new", None, 90 * DAY, 3)[0], "claude");
    }

}
