use crate::os::slash;
use crate::paths::name_of;
use crate::search::{stem, words, FILLER};
use crate::short_text::one_line;
use serde::Serialize;
use std::collections::HashMap;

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
    let q: Vec<String> = words(query).into_iter().filter(|w| w.len() > 2 && !FILLER.contains(&w.as_str()) && !SESSION_WORDS.contains(&w.as_str()) && !crate::agents::registry::is_agent(w)).collect();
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
        .filter(|(_, k)| q.iter().all(|x| has(&words(&format!("{} {} {}", name_of(&k.folder), k.title.as_deref().unwrap_or(""), k.first.as_deref().unwrap_or(""))), x)))
        .map(|(s, k)| SessionHit { harness: k.harness.clone(), folder: k.folder.clone(), session: s.clone(), said: k.first.clone().unwrap_or_default(), title: k.title.clone(), at: k.at })
        .collect();
    let mut hits: Vec<(bool, SessionHit)> = groups.into_iter().filter_map(|(session, list)| {
        let folder = &list[0].folder;
        let k = kept.get(session)?;
        let title = k.title.clone();
        let named = words(&format!("{} {}", name_of(folder), title.as_deref().unwrap_or("")));
        let mut hay = named.clone();
        let said: Vec<(usize, &Prompt)> = list.iter().map(|p| {
            let w = words(&p.text);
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
    const HOUR: u64 = 3_600_000;
    let hour = |t: u64| (t / HOUR) % 24;
    let mut count: Vec<(String, usize)> = Vec::new();
    for p in prompts.iter().filter(|p| p.at <= now && now - p.at < 30 * 24 * HOUR) {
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
        let h = 3_600_000u64;
        let day = 24 * h;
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
