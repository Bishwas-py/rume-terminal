use crate::core::{self, Kept, Proc};
use crate::transcript;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

#[derive(PartialEq)]
pub enum Store {
    None,
    Transcripts(&'static str),
    Threads(&'static str),
}


pub struct Harness {
    pub bin: &'static str,
    pub home: &'static str,
    pub store: Store,
    pub history: Option<&'static str>,
    pub live: Option<&'static str>,
    pub images: Option<&'static str>,
    pub notes: Option<&'static str>,
    pub bin_dir: Option<&'static str>,
    pub resume: Option<&'static str>,
    pub value_flags: &'static [&'static str],
    pub one_run_flags: &'static [&'static str],
    pub ask: &'static [&'static str],
    pub answer: &'static [&'static str],
}

const BARE: Harness = Harness {
    bin: "",
    home: "",
    store: Store::None,
    history: None,
    live: None,
    images: None,
    notes: None,
    bin_dir: None,
    resume: None,
    value_flags: &[],
    one_run_flags: &[],
    ask: &[],
    answer: &[],
};

pub static ALL: &[Harness] = &[
    Harness {
        bin: "claude",
        home: ".claude",
        store: Store::Transcripts("projects"),
        history: Some("history.jsonl"),
        live: Some("sessions"),
        images: Some("claude-"),
        notes: Some("CLAUDE.md"),
        bin_dir: Some(".claude/local"),
        resume: Some("--resume"),
        value_flags: &["--model", "--permission-mode", "--add-dir", "--settings", "--agent", "--mcp-config", "--fallback-model", "--allowedTools", "--disallowedTools", "-r", "--resume"],
        one_run_flags: &["--resume", "-r", "--continue", "-c", "--print", "-p"],
        ask: &["-p", "--model", "haiku", "--no-session-persistence", "--strict-mcp-config", "--disable-slash-commands"],
        answer: &["-p", "--model", "haiku", "--no-session-persistence", "--strict-mcp-config", "--disable-slash-commands", "--tools", "WebSearch,WebFetch,Read,Grep,Glob"],
    },
    Harness {
        bin: "codex",
        home: ".codex",
        store: Store::Threads("state_"),
        resume: Some("resume"),
        value_flags: &["-m", "--model", "-s", "--sandbox", "-a", "--ask-for-approval", "-p", "--profile", "-c", "--config", "-C", "--cd", "resume"],
        one_run_flags: &["resume"],
        ask: &["exec", "-"],
        answer: &["exec", "--sandbox", "read-only", "-"],
        ..BARE
    },
    Harness { bin: "opencode", bin_dir: Some(".opencode/bin"), ..BARE },
    Harness { bin: "aider", ..BARE },
    Harness { bin: "gemini", notes: Some("GEMINI.md"), ..BARE },
    Harness { bin: "goose", ..BARE },
    Harness { bin: "amp", ..BARE },
    Harness { bin: "cursor-agent", ..BARE },
];

pub fn named(bin: &str) -> Option<&'static Harness> {
    ALL.iter().find(|h| h.bin == bin)
}

pub fn is_agent(bin: &str) -> bool {
    named(bin).is_some()
}

pub fn first_installed_that_answers(dirs: &[PathBuf]) -> Option<&'static Harness> {
    ALL.iter().find(|h| !h.ask.is_empty() && core::find_bin(h.bin, dirs).is_some())
}

pub fn bin_dirs(home: &Path) -> Vec<PathBuf> {
    ALL.iter().filter_map(|h| h.bin_dir).map(|d| home.join(d)).collect()
}

pub fn notes_files() -> Vec<&'static str> {
    ALL.iter().filter_map(|h| h.notes).collect()
}

pub fn with_sessions(home: &Path) -> impl Iterator<Item = &'static Harness> + '_ {
    ALL.iter().filter(move |h| h.store != Store::None && h.root(home).is_dir())
}

pub fn newest_each(all: impl IntoIterator<Item = (String, Kept)>) -> HashMap<String, Kept> {
    let mut out: HashMap<String, Kept> = HashMap::new();
    for (id, k) in all {
        if out.get(&id).is_none_or(|have| k.at > have.at) {
            out.insert(id, k);
        }
    }
    out
}

pub fn saved_in(home: &Path, folder: &str, n: usize) -> Vec<Saved> {
    let mut all: Vec<Saved> = with_sessions(home).flat_map(|h| h.in_folder(home, folder, n)).collect();
    all.sort_by(|a, b| b.at.cmp(&a.at));
    all.truncate(n);
    all
}

pub fn under(procs: &[Proc], shell: u32) -> Option<(&'static Harness, u32)> {
    let mut stack = vec![shell];
    while let Some(p) = stack.pop() {
        for c in procs.iter().filter(|c| c.ppid == p) {
            if let Some(h) = named(core::prog(&c.cmd)) {
                return Some((h, c.pid));
            }
            stack.push(c.pid);
        }
    }
    None
}

pub fn running(procs: &[Proc], shell: u32) -> Option<(Option<&'static Harness>, &Proc)> {
    if let Some((h, pid)) = under(procs, shell) {
        return procs.iter().find(|p| p.pid == pid).map(|p| (Some(h), p));
    }
    foreground(procs, shell).or_else(|| procs.iter().find(|p| p.ppid == shell && p.secs >= 1)).map(|p| (None, p))
}

pub fn foreground(procs: &[Proc], shell: u32) -> Option<&Proc> {
    let front = procs.iter().find(|p| p.pid == shell)?.tpgid;
    procs.iter().find(|p| p.pid == front && front != shell)
}

pub struct Saved {
    pub id: String,
    pub file: PathBuf,
    pub title: Option<String>,
    pub name: String,
    pub at: u64,
}

fn filed_folder(path: &Path, tail: &str) -> Option<String> {
    let head = transcript::head(path).unwrap_or_default();
    let dir = path.parent()?.file_name()?.to_str()?;
    transcript::cwd_filed_as(tail, dir).or_else(|| transcript::cwd_filed_as(&head, dir)).or_else(|| transcript::transcript_cwd(&head)).or_else(|| transcript::transcript_cwd(tail))
}

fn ms(t: SystemTime) -> u64 {
    t.duration_since(SystemTime::UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)
}

impl Harness {
    pub fn root(&self, home: &Path) -> PathBuf {
        home.join(self.home)
    }

    pub fn folder_dir(&self, home: &Path, folder: &str) -> Option<PathBuf> {
        match self.store {
            Store::Transcripts(dir) => Some(self.root(home).join(dir).join(core::path_slug(folder))),
            _ => None,
        }
    }

    fn threads_db(&self, home: &Path) -> Option<PathBuf> {
        let Store::Threads(prefix) = self.store else { return None };
        std::fs::read_dir(self.root(home)).into_iter().flatten().flatten().map(|e| e.path())
            .filter(|p| p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with(prefix) && n.ends_with(".sqlite")))
            .max_by_key(|p| p.file_stem().and_then(|s| s.to_str()?.strip_prefix(prefix)?.parse::<u32>().ok()).unwrap_or(0))
    }

    fn threads(&self, home: &Path, folder: Option<&str>) -> Vec<(String, Kept, PathBuf)> {
        let Some(db) = self.threads_db(home) else { return Vec::new() };
        let read = || -> rusqlite::Result<Vec<(String, Kept, PathBuf)>> {
            let conn = rusqlite::Connection::open_with_flags(db, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)?;
            let mut q = conn.prepare(
                "select id, cwd, coalesce(nullif(name, ''), nullif(title, '')), first_user_message, coalesce(updated_at_ms, updated_at * 1000), rollout_path \
                 from threads where archived = 0 and (?1 is null or cwd = ?1) order by updated_at desc limit 1000",
            )?;
            let rows = q.query_map([folder], |r| {
                let first: String = r.get(3)?;
                let kept = Kept { harness: self.bin.into(), folder: r.get(1)?, title: r.get(2)?, first: (!first.is_empty()).then_some(first), at: r.get::<_, i64>(4)? as u64 };
                Ok((r.get::<_, String>(0)?, kept, PathBuf::from(r.get::<_, String>(5)?)))
            })?;
            rows.collect()
        };
        read().unwrap_or_default()
    }

    // ponytail: two codex chats in one folder started together may swap names; codex does not say which process owns a thread.
    pub fn live_thread(&self, home: &Path, cwd: &str, since_ms: u64) -> Option<(String, Option<String>)> {
        let conn = rusqlite::Connection::open_with_flags(self.threads_db(home)?, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY).ok()?;
        conn.query_row(
            "select id, coalesce(nullif(name, ''), nullif(title, '')) from threads \
             where archived = 0 and cwd = ?1 and updated_at_ms >= ?2 order by updated_at_ms desc limit 1",
            rusqlite::params![cwd, since_ms as i64],
            |r| Ok((r.get(0)?, r.get::<_, Option<String>>(1)?.map(|n| core::one_line(&n)))),
        ).ok()
    }

    fn transcripts(&self, home: &Path) -> Vec<(PathBuf, SystemTime)> {
        let Store::Transcripts(dir) = self.store else { return Vec::new() };
        std::fs::read_dir(self.root(home).join(dir)).into_iter().flatten().flatten()
            .flat_map(|d| std::fs::read_dir(d.path()).into_iter().flatten().flatten())
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|x| x == "jsonl"))
            .filter_map(|p| Some((p.clone(), p.metadata().ok()?.modified().ok()?)))
            .collect()
    }

    pub fn kept(&self, home: &Path, cache: &mut HashMap<PathBuf, (SystemTime, Kept)>) -> Vec<(String, Kept)> {
        if let Store::Threads(_) = self.store {
            return self.threads(home, None).into_iter().map(|(id, k, _)| (id, k)).collect();
        }
        let files = self.transcripts(home);
        cache.retain(|p, (_, k)| k.harness != self.bin || files.iter().any(|(f, _)| f == p));
        files.into_iter().filter_map(|(path, at)| {
            if !cache.get(&path).is_some_and(|(seen, _)| *seen == at) {
                let text = transcript::tail(&path).unwrap_or_default();
                let kept = Kept { harness: self.bin.into(), title: transcript::session_title(&text), folder: filed_folder(&path, &text).unwrap_or_default(), at: ms(at), first: None };
                cache.insert(path.clone(), (at, kept));
            }
            Some((path.file_stem()?.to_string_lossy().into_owned(), cache.get(&path)?.1.clone()))
        }).collect()
    }

    pub fn in_folder(&self, home: &Path, folder: &str, n: usize) -> Vec<Saved> {
        if let Store::Threads(_) = self.store {
            return self.threads(home, Some(folder)).into_iter().take(n).map(|(id, k, file)| {
                let name = k.title.clone().or(k.first.clone()).unwrap_or_default();
                Saved { id, file, title: k.title, name, at: k.at }
            }).collect();
        }
        let Some(dir) = self.folder_dir(home, folder) else { return Vec::new() };
        let mut files: Vec<(SystemTime, PathBuf)> = std::fs::read_dir(dir).into_iter().flatten().flatten()
            .filter(|e| e.path().extension().is_some_and(|x| x == "jsonl"))
            .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path())))
            .collect();
        files.sort_by(|a, b| b.0.cmp(&a.0));
        files.into_iter().take(n).filter_map(|(at, file)| {
            let text = transcript::tail(&file)?;
            Some(Saved { id: file.file_stem()?.to_string_lossy().into_owned(), title: transcript::session_title(&text), name: transcript::session_name(&text), at: ms(at), file })
        }).collect()
    }

    fn live_file(&self, home: &Path, pid: u32) -> Option<String> {
        std::fs::read_to_string(self.root(home).join(self.live?).join(format!("{pid}.json"))).ok()
    }

    pub fn live_name(&self, home: &Path, pid: u32) -> Option<Option<String>> {
        let live = transcript::live_session_name(&self.live_file(home, pid)?);
        Some(live.or_else(|| self.live_transcript(home, pid).as_deref().and_then(transcript::session_title)))
    }

    fn live_json(&self, home: &Path, pid: u32) -> Option<serde_json::Value> {
        serde_json::from_str(&self.live_file(home, pid)?).ok()
    }

    pub fn live_session(&self, home: &Path, pid: u32) -> Option<String> {
        self.live_json(home, pid)?["sessionId"].as_str().map(String::from)
    }

    pub fn live_started(&self, home: &Path, pid: u32) -> Option<u64> {
        self.live_json(home, pid)?["startedAt"].as_u64()
    }

    pub fn live_transcript(&self, home: &Path, pid: u32) -> Option<String> {
        transcript::tail(&self.live_transcript_file(home, pid)?)
    }

    pub fn live_transcript_file(&self, home: &Path, pid: u32) -> Option<std::path::PathBuf> {
        let Store::Transcripts(store) = &self.store else { return None };
        let file = format!("{}.jsonl", self.live_session(home, pid)?);
        Some(std::fs::read_dir(self.root(home).join(store)).ok()?.flatten().map(|d| d.path().join(&file))
            .filter_map(|p| Some((p.metadata().ok()?.modified().ok()?, p))).max()?.1)
    }

    pub fn live_pid(&self, home: &Path, session: &str) -> Option<u32> {
        let dir = self.live?;
        std::fs::read_dir(self.root(home).join(dir)).into_iter().flatten().flatten()
            .filter_map(|e| serde_json::from_str::<serde_json::Value>(&std::fs::read_to_string(e.path()).ok()?).ok())
            .find(|v| v["sessionId"] == session)
            .and_then(|v| v["pid"].as_u64())
            .map(|p| p as u32)
    }

    pub fn carry(&self, home: &Path, from: &str, to: &str) -> Result<String, String> {
        let latest = self.in_folder(home, from, 1).into_iter().next().ok_or("couldn't find this chat's saved history")?;
        let (Some(here), Some(there)) = (self.folder_dir(home, from), self.folder_dir(home, to)) else { return Ok(latest.id) };
        if here == there {
            return Err(format!("this chat already belongs to {}", core::name_of(to)));
        }
        std::fs::create_dir_all(&there).map_err(|e| e.to_string())?;
        std::fs::copy(&latest.file, there.join(latest.file.file_name().ok_or("bad session file")?)).map_err(|e| e.to_string())?;
        Ok(latest.id)
    }

    pub fn resume_command(&self, recent: &[&str], session: &str) -> Option<String> {
        let word = self.resume?;
        let mut out = vec![self.bin.to_string()];
        if let Some(last) = recent.iter().rev().find(|c| c.split_whitespace().next() == Some(self.bin)) {
            let tokens: Vec<&str> = last.split_whitespace().skip(1).collect();
            let mut i = 0;
            while i < tokens.len() {
                let t = tokens[i];
                let value = tokens.get(i + 1).filter(|n| self.value_flags.contains(&t) && !n.starts_with('-'));
                if !self.one_run_flags.contains(&t) && (t.starts_with('-') || value.is_some()) {
                    out.push(t.into());
                    out.extend(value.map(|v| v.to_string()));
                }
                i += 1 + value.is_some() as usize;
            }
        }
        out.extend([word.to_string(), session.to_string()]);
        Some(out.join(" "))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_agent_is_known_once_and_bare_ones_have_no_sessions() {
        let mut bins: Vec<_> = ALL.iter().map(|h| h.bin).collect();
        bins.sort();
        bins.dedup();
        assert_eq!(bins.len(), ALL.len());
        assert!(is_agent("claude") && is_agent("codex") && is_agent("aider") && !is_agent("vim"));
        assert!(named("aider").unwrap().resume_command(&[], "x").is_none());
        assert_eq!(notes_files(), ["CLAUDE.md", "GEMINI.md"]);
    }

    #[test]
    fn resuming_keeps_the_flags_they_launch_each_agent_with() {
        let id = "abc-123";
        let claude = |recent: &[&str]| named("claude").unwrap().resume_command(recent, id).unwrap();
        assert_eq!(claude(&["ls", "claude --dangerously-skip-permissions --resume old-id", "git push"]), "claude --dangerously-skip-permissions --resume abc-123");
        assert_eq!(claude(&["claude --model opus -c", "claude"]), "claude --resume abc-123");
        assert_eq!(claude(&["claude --model opus \"fix the bar\""]), "claude --model opus --resume abc-123");
        assert_eq!(claude(&["claude -r old --permission-mode plan"]), "claude --permission-mode plan --resume abc-123");
        assert_eq!(claude(&["vim x", "claudette", "codex --full-auto"]), "claude --resume abc-123");
        let codex = |recent: &[&str]| named("codex").unwrap().resume_command(recent, id).unwrap();
        assert_eq!(codex(&["claude --dangerously-skip-permissions", "codex --dangerously-bypass-approvals-and-sandbox -m gpt-5 \"fix it\""]), "codex --dangerously-bypass-approvals-and-sandbox -m gpt-5 resume abc-123");
        assert_eq!(codex(&["codex resume old-id --full-auto"]), "codex --full-auto resume abc-123");
        assert_eq!(codex(&[]), "codex resume abc-123");
    }

    #[test]
    fn a_session_copied_to_another_folder_counts_once_at_its_newest_copy() {
        let k = |folder: &str, at: u64| Kept { harness: "claude".into(), title: None, folder: folder.into(), at, first: None };
        let all = newest_each(vec![("s1".into(), k("/p/alpha", 90)), ("s1".into(), k("/home", 10)), ("s2".into(), k("/p/beta", 5))]);
        assert_eq!(all.len(), 2);
        assert_eq!(all["s1"].folder, "/p/alpha");
        let all = newest_each(vec![("s1".into(), k("/home", 10)), ("s1".into(), k("/p/alpha", 90))]);
        assert_eq!(all["s1"].folder, "/p/alpha");
    }

    #[test]
    fn the_agent_running_in_a_tab_is_found_by_name_under_its_shell() {
        let p = |pid: u32, ppid: u32, cmd: &str| Proc { pid, ppid, tpgid: 0, secs: 1, cmd: cmd.into() };
        let procs = [p(10, 1, "-zsh"), p(11, 10, "/opt/bin/codex --full-auto"), p(20, 1, "-zsh"), p(21, 20, "node /usr/lib/node_modules/claude"), p(22, 21, "rg x")];
        assert_eq!(under(&procs, 10).map(|(h, pid)| (h.bin, pid)), Some(("codex", 11)));
        assert_eq!(under(&procs, 20).map(|(h, pid)| (h.bin, pid)), Some(("claude", 21)));
        assert!(under(&procs, 1).is_some_and(|(_, pid)| pid == 11 || pid == 21));
        assert!(under(&[p(30, 1, "-zsh"), p(31, 30, "vim")], 30).is_none());
    }

    #[test]
    fn the_program_in_front_of_a_tab_is_the_one_holding_its_terminal() {
        let p = |pid: u32, ppid: u32, front: u32, secs: u64, cmd: &str| Proc { pid, ppid, tpgid: front, secs, cmd: cmd.into() };
        assert_eq!(foreground(&[p(60, 1, 61, 9, "-zsh")], 60), None);
        assert_eq!(foreground(&[], 20), None);
        assert_eq!(foreground(&[p(30, 1, 31, 9, "-zsh"), p(31, 30, 31, 5, "cat")], 30).map(|f| f.pid), Some(31));
        assert_eq!(foreground(&[p(30, 1, 30, 9, "-zsh"), p(31, 30, 30, 5, "sleep 9")], 30), None);
    }

    #[test]
    fn a_tab_is_busy_with_its_agent_its_foreground_program_or_a_job_left_in_the_background() {
        let p = |pid: u32, ppid: u32, front: u32, secs: u64, cmd: &str| Proc { pid, ppid, tpgid: front, secs, cmd: cmd.into() };
        assert!(running(&[p(60, 1, 60, 9, "-zsh")], 60).is_none());
        assert!(running(&[p(60, 1, 60, 9, "-zsh"), p(61, 60, 60, 0, "git status")], 60).is_none());
        let agent = [p(30, 1, 31, 9, "-zsh"), p(31, 30, 31, 400, "node /opt/bin/claude"), p(32, 31, 31, 2, "rg foo")];
        assert_eq!(running(&agent, 30).map(|(h, p)| (h.map(|h| h.bin), p.pid)), Some((Some("claude"), 31)));
        let server = [p(40, 1, 41, 9, "-zsh"), p(41, 40, 41, 120, "python3 -m http.server")];
        assert_eq!(running(&server, 40).map(|(h, p)| (h.is_none(), p.pid)), Some((true, 41)));
        let job = [p(50, 1, 50, 9, "-zsh"), p(51, 50, 51, 30, "node server.js")];
        assert_eq!(running(&job, 50).map(|(_, p)| p.pid), Some(51));
    }

    #[test]
    fn a_running_agent_says_which_session_it_is_from_its_live_file() {
        let home = tempfile::tempdir().unwrap();
        let claude = named("claude").unwrap();
        let live = home.path().join(".claude/sessions");
        std::fs::create_dir_all(&live).unwrap();
        std::fs::write(live.join("42.json"), r#"{"pid":42,"sessionId":"abc-123","name":"beta work"}"#).unwrap();
        assert_eq!(claude.live_session(home.path(), 42).as_deref(), Some("abc-123"));
        assert_eq!(claude.live_name(home.path(), 42), Some(Some("beta work".into())));
        assert_eq!(claude.live_session(home.path(), 7), None);
        assert!(ALL.iter().filter(|h| h.live.is_none()).all(|h| h.live_session(home.path(), 42).is_none()));
    }

    #[test]
    fn a_made_up_live_name_gives_way_to_the_title_in_its_history() {
        let home = tempfile::tempdir().unwrap();
        let claude = named("claude").unwrap();
        let live = home.path().join(".claude/sessions");
        let chats = home.path().join(".claude/projects/-p-beta");
        std::fs::create_dir_all(&live).unwrap();
        std::fs::create_dir_all(&chats).unwrap();
        std::fs::write(live.join("42.json"), r#"{"pid":42,"sessionId":"abc","name":"beta-9e","nameSource":"derived"}"#).unwrap();
        std::fs::write(live.join("43.json"), r#"{"pid":43,"sessionId":"new","name":"beta-1a","nameSource":"derived"}"#).unwrap();
        std::fs::write(chats.join("abc.jsonl"), "{\"type\":\"custom-title\",\"customTitle\":\"beta-flow\"}\n").unwrap();
        assert_eq!(claude.live_name(home.path(), 42), Some(Some("beta-flow".into())));
        assert_eq!(claude.live_name(home.path(), 43), Some(None));
    }

    #[test]
    fn a_running_codex_is_named_by_the_thread_it_used_in_its_folder_since_it_started() {
        let home = tempfile::tempdir().unwrap();
        let codex = named("codex").unwrap();
        std::fs::create_dir_all(home.path().join(".codex")).unwrap();
        let db = rusqlite::Connection::open(home.path().join(".codex/state_5.sqlite")).unwrap();
        db.execute_batch(
            "create table threads (id text, cwd text, name text, title text, updated_at_ms integer, archived integer);
             insert into threads values ('old', '/p/alpha', 'last week', 'x', 1000, 0);
             insert into threads values ('t1', '/p/alpha', '', 'fix the login bug', 5000, 0);
             insert into threads values ('t2', '/p/beta', 'beta work', 'x', 6000, 0);",
        ).unwrap();
        assert_eq!(codex.live_thread(home.path(), "/p/alpha", 4000), Some(("t1".into(), Some("fix the login bug".into()))));
        assert_eq!(codex.live_thread(home.path(), "/p/beta", 4000), Some(("t2".into(), Some("beta work".into()))));
        assert_eq!(codex.live_thread(home.path(), "/p/alpha", 9000), None);
        assert_eq!(named("claude").unwrap().live_thread(home.path(), "/p/alpha", 0), None);
    }
}
