use crate::agents::registry;
use crate::clock::{epoch_ms, DAY_MS, HOUR_MS};
use crate::os::{slash, Slash};
use crate::paths::{dir_entries, home, name_of, path_slug};
use crate::search::{search_words, stem, FILLER};
use crate::short_text::one_line;
use crate::state::App;
use crate::system::process::{alive, off_main};
use serde::Serialize;
use std::collections::HashMap;
use std::path::PathBuf;
use tauri::State;

fn history_files() -> Vec<PathBuf> {
    let h = home();
    registry::ALL.iter().filter_map(|x| Some(x.root(&h).join(x.history?))).filter(|p| p.is_file()).collect()
}

pub(crate) fn read_histories() -> (Vec<RecentFolder>, Vec<Prompt>, Vec<Option<std::time::SystemTime>>) {
    let (mut folders, mut prompts, mut stamps) = (Vec::new(), Vec::new(), Vec::new());
    for file in history_files() {
        stamps.push(file.metadata().and_then(|m| m.modified()).ok());
        let (f, p) = parse_history(&std::fs::read_to_string(&file).unwrap_or_default());
        folders.extend(f);
        prompts.extend(p);
    }
    folders.sort_by(|a, b| b.at.cmp(&a.at));
    (folders, prompts, stamps)
}

pub(crate) fn fresh_prompts(st: &App) {
    let now: Vec<_> = history_files().iter().map(|f| f.metadata().and_then(|m| m.modified()).ok()).collect();
    let mut seen = st.history_at.lock().unwrap();
    if *seen != now {
        let (_, prompts, stamps) = read_histories();
        *seen = stamps;
        *st.prompts.lock().unwrap() = prompts;
    }
}

pub(crate) fn kept_sessions(st: &App) -> HashMap<String, Kept> {
    let h = home();
    let mut cache = st.titles.lock().unwrap();
    registry::newest_each(registry::with_sessions(&h).flat_map(|x| x.kept(&h, &mut cache)).collect::<Vec<_>>())
}

fn recent_commands(st: &App, bin: &str) -> Vec<String> {
    let events = st.events.lock().unwrap();
    let mut out: Vec<String> = events.iter().rev().filter_map(|e| e.cmd.clone()).filter(|c| c.split_whitespace().next() == Some(bin)).take(20).collect();
    out.reverse();
    out
}

#[tauri::command]
pub(crate) fn resume_for(st: State<App>, session: String) -> Result<(String, Option<u32>), String> {
    let h = home();
    let kept = kept_sessions(&st).remove(&session).ok_or("that session is gone")?;
    let agent = registry::named(&kept.harness).ok_or("unknown agent")?;
    let recent = recent_commands(&st, agent.bin);
    let cmd = agent.resume_command(&recent.iter().map(String::as_str).collect::<Vec<_>>(), &session).ok_or(format!("{} can't resume a session", agent.bin))?;
    Ok((cmd, agent.live_pid(&h, &session).filter(|p| alive(*p))))
}

pub(crate) fn pasted_images(folders: &[String]) -> Vec<(String, u64, String)> {
    let mut roots = vec![PathBuf::from("/private/tmp"), std::env::temp_dir()];
    roots.dedup();
    pasted_images_in(&roots, folders)
}

fn pasted_images_in(roots: &[PathBuf], folders: &[String]) -> Vec<(String, u64, String)> {
    let prefixes: Vec<&str> = registry::ALL.iter().filter_map(|h| h.images).collect();
    let dirs = roots.iter().flat_map(|r| dir_entries(r))
        .filter(|e| prefixes.iter().any(|p| e.file_name().to_string_lossy().starts_with(p)))
        .flat_map(|e| dir_entries(&e.path()));
    let mut out = Vec::new();
    for project in dirs {
        let dir_name = project.file_name().slash();
        let folder = folders.iter().find(|f| path_slug(f) == dir_name).cloned().unwrap_or_default();
        for session in dir_entries(&project.path()) {
            for img in dir_entries(&session.path().join("images")) {
                let at = img.metadata().and_then(|m| m.modified()).map_or(0, epoch_ms);
                out.push((img.path().slash(), at, folder.clone()));
            }
        }
    }
    out
}

#[derive(Serialize)]
pub(crate) struct SavedSession {
    file: String,
    name: String,
    at: u64,
}

#[tauri::command]
pub(crate) async fn folder_sessions(folder: String) -> Vec<SavedSession> {
    off_main(move || {
        registry::saved_in(&home(), &folder, 12).into_iter()
            .filter(|s| !s.name.is_empty())
            .map(|s| SavedSession { file: s.file.slash(), name: s.name, at: s.at })
            .collect()
    })
    .await
    .unwrap_or_default()
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct RecentFolder {
    pub path: String,
    pub last: String,
    pub at: u64,
}

#[derive(Debug, Clone, Serialize, PartialEq, Default)]
pub struct Prompt {
    pub folder: String,
    pub text: String,
    pub at: u64,
    pub session: String,
}

pub(crate) fn prompts_in(prompts: &[Prompt], folder: &str, limit: usize, chars: usize) -> Vec<String> {
    prompts.iter().rev().filter(|p| p.folder == folder).take(limit).map(|p| p.text.chars().take(chars).collect()).collect()
}

#[derive(Debug, Clone, PartialEq)]
pub struct SessionHit {
    pub harness: String,
    pub folder: String,
    pub session: String,
    pub said: String,
    pub title: Option<String>,
    pub at: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Kept {
    pub harness: String,
    pub title: Option<String>,
    pub folder: String,
    pub at: u64,
    pub first: Option<String>,
}

pub fn recent_sessions(kept: &HashMap<String, Kept>, n: usize) -> Vec<(String, String, &Kept)> {
    let mut all: Vec<(String, String, &Kept)> = kept.iter()
        .filter_map(|(id, k)| Some((id.clone(), k.title.clone().or_else(|| k.first.clone())?, k)))
        .collect();
    all.sort_by(|a, b| b.2.at.cmp(&a.2.at));
    all.truncate(n);
    all
}

pub fn session_hits(prompts: &[Prompt], kept: &HashMap<String, Kept>, query: &str, n: usize) -> Vec<SessionHit> {
    let q: Vec<String> = search_words(query).into_iter().filter(|w| w.len() > 2 && !FILLER.contains(&w.as_str()) && !SESSION_WORDS.contains(&w.as_str()) && !crate::agents::registry::is_agent(w)).collect();
    if q.is_empty() {
        return vec![];
    }
    let has = |hay: &[String], w: &String| hay.iter().any(|h| h.starts_with(w.as_str()) || stem(h) == stem(w));
    let mut groups: HashMap<&str, Vec<&Prompt>> = HashMap::new();
    for p in prompts.iter().filter(|p| kept.contains_key(&p.session)) {
        groups.entry(&p.session).or_default().push(p);
    }
    let orphans: Vec<SessionHit> = kept.iter()
        .filter(|(s, k)| !groups.contains_key(s.as_str()) && !k.folder.is_empty())
        .filter(|(_, k)| q.iter().all(|x| has(&search_words(&format!("{} {} {}", name_of(&k.folder), k.title.as_deref().unwrap_or(""), k.first.as_deref().unwrap_or(""))), x)))
        .map(|(s, k)| SessionHit { harness: k.harness.clone(), folder: k.folder.clone(), session: s.clone(), said: k.first.clone().unwrap_or_default(), title: k.title.clone(), at: k.at })
        .collect();
    let mut hits: Vec<(bool, SessionHit)> = groups.into_iter().filter_map(|(session, list)| {
        let folder = &list[0].folder;
        let k = kept.get(session)?;
        let title = k.title.clone();
        let named = search_words(&format!("{} {}", name_of(folder), title.as_deref().unwrap_or("")));
        let mut hay = named.clone();
        let said: Vec<(usize, &Prompt)> = list.iter().map(|p| {
            let w = search_words(&p.text);
            hay.extend(w.iter().cloned());
            (q.iter().filter(|x| has(&w, x)).count(), *p)
        }).collect();
        if !q.iter().all(|x| has(&hay, x)) {
            return None;
        }
        let best = said.iter().max_by_key(|(n, p)| (*n, std::cmp::Reverse(p.at)))?.1;
        let at = list.iter().map(|p| p.at).max()?;
        Some((q.iter().all(|x| has(&named, x)), SessionHit { harness: k.harness.clone(), folder: folder.clone(), session: session.into(), said: best.text.clone(), title, at }))
    }).collect();
    hits.extend(orphans.into_iter().map(|h| (true, h)));
    hits.sort_by(|a, b| b.0.cmp(&a.0).then(b.1.at.cmp(&a.1.at)));
    hits.into_iter().take(n).map(|(_, h)| h).collect()
}

const SESSION_WORDS: &[&str] = &["session", "sessions", "chat", "chats", "conversation", "project"];

pub fn parse_history(jsonl: &str) -> (Vec<RecentFolder>, Vec<Prompt>) {
    let mut prompts = Vec::new();
    let mut folders: Vec<RecentFolder> = Vec::new();
    for line in jsonl.lines() {
        let Ok(v) = serde_json::from_str::<serde_json::Value>(line) else { continue };
        let (Some(text), Some(folder)) = (v["display"].as_str(), v["project"].as_str()) else { continue };
        let folder = slash(folder);
        let folder = folder.as_str();
        let text = one_line(text);
        if text.is_empty() || text.starts_with('/') {
            continue;
        }
        let at = v["timestamp"].as_u64().unwrap_or(0);
        match folders.iter_mut().find(|f| f.path == folder) {
            Some(f) if f.at <= at => {
                f.last = text.clone();
                f.at = at;
            }
            Some(_) => {}
            None => folders.push(RecentFolder { path: folder.into(), last: text.clone(), at }),
        }
        prompts.push(Prompt { folder: folder.into(), text, at, session: v["sessionId"].as_str().unwrap_or_default().into() });
    }
    folders.sort_by(|a, b| b.at.cmp(&a.at));
    (folders, prompts)
}

pub fn usual_folders(prompts: &[Prompt], now: u64, take: usize) -> Vec<String> {
    let hour = |t: u64| (t / HOUR_MS) % 24;
    let mut count: Vec<(String, usize)> = Vec::new();
    for p in prompts.iter().filter(|p| p.at <= now && now - p.at < 30 * DAY_MS) {
        let d = (hour(p.at) + 24 - hour(now)) % 24;
        if d > 1 && d < 23 {
            continue;
        }
        match count.iter_mut().find(|(f, _)| *f == p.folder) {
            Some(c) => c.1 += 1,
            None => count.push((p.folder.clone(), 1)),
        }
    }
    count.sort_by(|a, b| b.1.cmp(&a.1));
    count.into_iter().take(take).map(|(f, _)| f).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pasted_images_are_found_under_an_agents_temp_folder_and_tied_to_their_project() {
        let tmp = crate::test_folders::dir_with(&[]);
        let images = tmp.path().join("claude-501/-p-app/s1/images");
        std::fs::create_dir_all(&images).unwrap();
        std::fs::write(images.join("a.png"), "x").unwrap();
        std::fs::create_dir_all(tmp.path().join("other-501/-p-app/s1/images")).unwrap();
        std::fs::write(tmp.path().join("other-501/-p-app/s1/images/b.png"), "x").unwrap();
        let found = pasted_images_in(&[tmp.path().to_path_buf()], &["/p/app".to_string()]);
        assert_eq!(found.len(), 1);
        assert!(found[0].0.ends_with("/a.png") && found[0].1 > 0, "{found:?}");
        assert_eq!(found[0].2, "/p/app");
        assert_eq!(pasted_images_in(&[tmp.path().to_path_buf()], &[])[0].2, "", "an unknown project stays unnamed");
    }

    #[test]
    fn prompts_in_a_folder_come_newest_first_clipped_and_stop_at_the_limit() {
        let p = |at, folder: &str, text: &str| Prompt { folder: folder.into(), text: text.into(), at, session: String::new() };
        let prompts = [p(1, "/a", "first ask"), p(2, "/b", "elsewhere"), p(3, "/a", "second ask"), p(4, "/a", "thïrd ask")];
        assert_eq!(prompts_in(&prompts, "/a", 2, 100), ["thïrd ask", "second ask"]);
        assert_eq!(prompts_in(&prompts, "/a", 9, 3), ["thï", "sec", "fir"]);
        assert!(prompts_in(&prompts, "/c", 9, 100).is_empty());
    }

    const HISTORY: &str = r#"{"display":"build the racing game lobby","timestamp":1000,"project":"/p/pact-racers"}
{"display":"/exit","timestamp":2000,"project":"/p/pact-racers"}
not json at all
{"display":"fix the   favicon\nplease","timestamp":3000,"project":"/p/site"}
{"display":"add multiplayer sync","timestamp":4000,"project":"/p/pact-racers"}"#;

    #[test]
    fn history_gives_folders_newest_first_with_last_real_prompt() {
        let (folders, _) = parse_history(HISTORY);
        assert_eq!(folders.len(), 2);
        assert_eq!(folders[0].path, crate::os::slash("/p/pact-racers"));
        assert_eq!(folders[0].last, "add multiplayer sync");
        assert_eq!(folders[0].at, 4000);
        assert_eq!(folders[1].path, crate::os::slash("/p/site"));
        assert_eq!(folders[1].last, "fix the favicon please");
    }

    #[test]
    fn history_prompts_skip_slash_commands_and_bad_lines() {
        let (_, prompts) = parse_history(HISTORY);
        let texts: Vec<_> = prompts.iter().map(|p| p.text.as_str()).collect();
        assert_eq!(texts, ["build the racing game lobby", "fix the favicon please", "add multiplayer sync"]);
    }

    #[test]
    fn the_newest_sessions_of_every_agent_come_first() {
        let k = |harness: &str, title: Option<&str>, first: Option<&str>, at: u64| Kept { harness: harness.into(), title: title.map(String::from), folder: "/p/alpha".into(), at, first: first.map(String::from) };
        let kept: HashMap<String, Kept> = [
            ("a".into(), k("claude", Some("old work"), None, 10)),
            ("b".into(), k("codex", None, Some("speed up the query"), 50)),
            ("c".into(), k("claude", None, None, 90)),
            ("d".into(), k("claude", Some("newest"), None, 70)),
        ].into();
        let got: Vec<(String, String)> = recent_sessions(&kept, 2).into_iter().map(|(id, title, _)| (id, title)).collect();
        assert_eq!(got, [("d".to_string(), "newest".to_string()), ("b".to_string(), "speed up the query".to_string())]);
    }

    #[test]
    fn sessions_are_found_by_what_was_asked_in_them_and_their_folder() {
        let p = |folder: &str, session: &str, text: &str, at: u64| Prompt { folder: folder.into(), session: session.into(), text: text.into(), at };
        let prompts = [
            p("/p/beta-tool", "s1", "let's redesign the dashboard header", 10),
            p("/p/beta-tool", "s1", "make the export button bigger", 20),
            p("/p/beta-tool", "s2", "fix the tab bar", 30),
            p("/p/site", "s3", "the dashboard looks off", 40),
            p("/p/beta-tool", "", "old prompt with no session", 50),
        ];
        let k = |title: Option<&str>, folder: &str, at: u64| Kept { harness: "claude".into(), title: title.map(String::from), folder: folder.into(), at, first: None };
        let mut kept: HashMap<String, Kept> = [("s1", k(None, "/p/beta-tool", 21)), ("s2", k(Some("Betatool.dev dashboard"), "/p/beta-tool", 31)), ("s3", k(None, "/p/site", 41))]
            .into_iter().map(|(s, v)| (s.to_string(), v)).collect();
        kept.insert("c1".into(), Kept { harness: "codex".into(), title: None, folder: "/p/api".into(), at: 60, first: Some("speed up the dashboard query".into()) });
        let codex: Vec<_> = session_hits(&prompts, &kept, "dashboard query", 5).into_iter().map(|h| (h.session, h.harness, h.said)).collect();
        assert_eq!(codex, [("c1".to_string(), "codex".to_string(), "speed up the dashboard query".to_string())]);
        kept.remove("c1");
        kept.insert("s9".into(), k(Some("Beta dashboard launch"), "/p/beta-tool", 5));
        let orphan: Vec<_> = session_hits(&prompts, &kept, "beta dashboard launch", 5).into_iter().map(|h| (h.session, h.folder, h.at)).collect();
        assert_eq!(orphan, [("s9".to_string(), "/p/beta-tool".to_string(), 5)]);
        kept.remove("s9");
        let hits = session_hits(&prompts, &kept, "find me the claude session for dashboard of beta project", 5);
        assert_eq!(hits.iter().map(|h| h.session.as_str()).collect::<Vec<_>>(), ["s2", "s1"]);
        assert_eq!(hits[0].title.as_deref(), Some("Betatool.dev dashboard"));
        assert_eq!(hits[1].said, "let's redesign the dashboard header");
        assert_eq!(hits[1].at, 20);
        let titled: Vec<_> = session_hits(&prompts, &kept, "betatool dashboard", 5).into_iter().map(|h| h.session).collect();
        assert_eq!(titled, ["s2"]);
        let gone: HashMap<String, Kept> = [("s3".to_string(), k(None, "/p/site", 41))].into_iter().collect();
        assert_eq!(session_hits(&prompts, &gone, "dashboard", 5).into_iter().map(|h| h.session).collect::<Vec<_>>(), ["s3"]);
        assert!(session_hits(&prompts, &kept, "the session", 5).is_empty());
    }

    #[test]
    fn history_keeps_the_session_each_prompt_came_from() {
        let (_, prompts) = parse_history(r#"{"display":"hi there","timestamp":1,"project":"/p/a","sessionId":"abc"}"#);
        assert_eq!(prompts[0].session, "abc");
    }

    #[test]
    fn usual_folders_rank_by_work_near_this_hour() {
        let (h, day) = (HOUR_MS, DAY_MS);
        let now = 40 * day + 14 * h;
        let p = |folder: &str, at: u64| Prompt { folder: folder.into(), text: "x".into(), at, ..Default::default() };
        let prompts = vec![
            p("/a", now - day), p("/a", now - 2 * day + h), p("/a", now - 3 * day),
            p("/b", now - day - h / 2), p("/b", now - 5 * day),
            p("/c", now - day + 6 * h), p("/c", now - day + 6 * h), p("/c", now - day + 6 * h), p("/c", now - day + 6 * h),
            p("/d", now - 35 * day), p("/d", now - 35 * day),
        ];
        assert_eq!(usual_folders(&prompts, now, 5), vec!["/a", "/b"]);
        assert_eq!(usual_folders(&prompts, now, 1), vec!["/a"]);
    }

}
