use crate::agents::sessions::{pasted_images, Prompt};
use crate::clock::{ago, now, DAY_MS};
use crate::intent::matcher::Matcher;
use crate::paths::{name_of, or_home};
use crate::short_text::one_line;
use crate::state::App;
use crate::storage::activity::Event;
use crate::system::process::off_main;
use serde::Serialize;
use std::cmp::Reverse;
use std::collections::HashMap;
use tauri::{AppHandle, Manager};

pub struct Known {
    pub now: u64,
    pub today: u64,
    pub here: String,
    pub folders: Vec<String>,
    pub events: Vec<Event>,
    pub prompts: Vec<Prompt>,
    pub images: Vec<(String, u64, String)>,
    pub made: Vec<(String, u64, String)>,
}

#[derive(Serialize, Debug)]
pub struct Answer {
    pub text: String,
    pub folder: Option<String>,
}

const IMAGE: &[&str] = &["png", "jpg", "jpeg", "gif", "webp", "heic", "svg"];
const RUNNERS: &[&str] = &["npm", "run", "git", "bun", "yarn", "pnpm", "cargo", "make", "python", "python3", "sudo", "npx", "bunx", "go", "the"];

pub fn questions() -> Matcher {
    Matcher::from_json(include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/questions.json")))
}

pub fn answer(m: &Matcher, text: &str, k: &Known) -> Option<Answer> {
    resolve(&m.pick(text).ok()?.id, text, k)
}

fn said(text: String, folder: Option<&str>) -> Option<Answer> {
    Some(Answer { text, folder: folder.map(String::from) })
}

fn shorten(s: &str, n: usize) -> String {
    if s.chars().count() > n { format!("{}…", s.chars().take(n).collect::<String>()) } else { s.to_string() }
}

fn quote_clip(s: &str, n: usize) -> String {
    format!("\"{}\"", shorten(s, n))
}

fn ext(path: &str) -> String {
    path.rsplit_once('.').map(|(_, e)| e.to_lowercase()).unwrap_or_default()
}

fn mentioned_files(text: &str) -> Vec<String> {
    text.split(|c: char| c.is_whitespace() || c == '`' || c == '"' || c == '\'')
        .map(|t| t.trim_matches(|c: char| ",;:()[]<>".contains(c)).trim_end_matches('.'))
        .filter(|t| t.contains('.') && (t.contains(['/', '\\']) || t.starts_with('~')) && (1..=5).contains(&ext(t).len()) && !t.starts_with("http"))
        .map(String::from)
        .collect()
}

fn resolve(id: &str, text: &str, k: &Known) -> Option<Answer> {
    let mut cmds: Vec<&Event> = k.events.iter().filter(|e| e.cmd.is_some()).collect();
    cmds.sort_by_key(|e| Reverse(e.at));
    let mut prompts: Vec<&Prompt> = k.prompts.iter().collect();
    prompts.sort_by_key(|p| Reverse(p.at));
    let cmd = |e: &Event| e.cmd.clone().unwrap_or_default();
    let line = |what: &str, folder: &str, at: u64| format!("{what} · {} · {}", name_of(folder), ago(k.now, at));
    let files_said = |files: &[(String, u64, String)]| said(files.iter().take(5).map(|(f, at, folder)| line(f, folder, *at)).collect::<Vec<_>>().join("\n"), Some(&files.first()?.2));
    let lower = text.to_lowercase();
    match id {
        "q.last_command" => {
            let e = cmds.first()?;
            said(line(&cmd(e), &e.folder, e.at), Some(&e.folder))
        }
        "q.commands_today" => {
            let mut seen = Vec::new();
            let list: Vec<String> = cmds.iter().filter(|e| e.at >= k.today).filter(|e| { let c = cmd(e); !seen.contains(&c) && { seen.push(c); true } })
                .take(8).map(|e| line(&cmd(e), &e.folder, e.at)).collect();
            if list.is_empty() {
                let e = cmds.first()?;
                return said(format!("nothing run today yet. the last one was {}", line(&cmd(e), &e.folder, e.at)), Some(&e.folder));
            }
            said(list.join("\n"), cmds.first().map(|e| e.folder.as_str()))
        }
        "q.top_command" => {
            let top = tally(cmds.iter().map(|e| one_line(&cmd(e))));
            (!top.is_empty()).then_some(())?;
            said(top.iter().take(5).map(|(c, n)| format!("{c} · {n} time{}", if *n == 1 { "" } else { "s" })).collect::<Vec<_>>().join("\n"), None)
        }
        "q.when_command" => {
            let asked: Vec<&str> = lower.split(|c: char| !c.is_alphanumeric()).filter(|w| w.len() > 1).collect();
            let fits = |c: &str| {
                let own: Vec<String> = c.to_lowercase().split_whitespace().filter(|w| !RUNNERS.contains(w)).map(String::from).collect();
                !own.is_empty() && own.iter().all(|w| asked.iter().any(|a| a.starts_with(w.as_str()) || w.starts_with(a) && a.len() >= 4))
            };
            let e = cmds.iter().find(|e| fits(&cmd(e)))?;
            said(format!("last ran {}", line(&cmd(e), &e.folder, e.at)), Some(&e.folder))
        }
        "q.last_prompt" => {
            let p = prompts.first()?;
            said(line(&quote_clip(&p.text, 160), &p.folder, p.at), Some(&p.folder))
        }
        "q.prompts_today" => {
            let today: Vec<&&Prompt> = prompts.iter().filter(|p| p.at >= k.today).collect();
            if today.is_empty() {
                let p = prompts.first()?;
                return said(format!("nothing asked today yet. the last one was {}", line(&quote_clip(&p.text, 120), &p.folder, p.at)), Some(&p.folder));
            }
            let list: Vec<String> = today.iter().take(6).map(|p| line(&quote_clip(&p.text, 100), &p.folder, p.at)).collect();
            said(format!("{} today, newest first:\n{}", today.len(), list.join("\n")), Some(&today[0].folder))
        }
        "q.recent_images" | "q.recent_files" => {
            let want_images = id == "q.recent_images";
            let mut found: Vec<(String, u64, String)> = prompts.iter()
                .flat_map(|p| mentioned_files(&p.text).into_iter().map(move |f| (f, p.at, p.folder.clone())))
                .chain(if want_images { k.images.clone() } else { Vec::new() })
                .filter(|(f, _, _)| IMAGE.contains(&ext(f).as_str()) == want_images)
                .collect();
            found.sort_by_key(|f| Reverse(f.1));
            found.dedup_by(|a, b| a.0 == b.0);
            files_said(&found)
        }
        "q.made_files" => {
            let mut made = k.made.clone();
            made.sort_by_key(|f| Reverse(f.1));
            files_said(&made)
        }
        "q.last_folder" => {
            let (folder, at, what) = latest(k, None)?;
            said(format!("{} · {} · {what}", name_of(&folder), ago(k.now, at)), Some(&folder))
        }
        "q.top_folder" => {
            let week = k.now.saturating_sub(7 * DAY_MS);
            let top = tally(k.events.iter().filter(|e| e.at >= week).map(|e| e.folder.as_str()).chain(k.prompts.iter().filter(|p| p.at >= week).map(|p| p.folder.as_str())));
            let first = top.first()?.0.to_string();
            said(top.iter().take(3).map(|(f, n)| format!("{} · {n} things this week", name_of(f))).collect::<Vec<_>>().join("\n"), Some(&first))
        }
        "q.folder_story" => {
            let folder = k.folders.iter().filter(|f| { let n = name_of(f).to_lowercase(); n.len() > 2 && lower.contains(&n) }).max_by_key(|f| name_of(f).len()).cloned()
                .unwrap_or_else(|| k.here.clone());
            let asks = prompts.iter().filter(|p| p.folder == folder).take(3).map(|p| format!("asked {} · {}", quote_clip(&p.text, 90), ago(k.now, p.at)));
            let runs = cmds.iter().filter(|e| e.folder == folder).take(3).map(|e| format!("ran {} · {}", cmd(e), ago(k.now, e.at)));
            let lines: Vec<String> = asks.chain(runs).collect();
            if lines.is_empty() {
                return said(format!("nothing recorded in {} yet", name_of(&folder)), Some(&folder));
            }
            said(format!("{}:\n{}", name_of(&folder), lines.join("\n")), Some(&folder))
        }
        _ => None,
    }
}

fn tally<K: std::hash::Hash + Ord>(items: impl IntoIterator<Item = K>) -> Vec<(K, usize)> {
    let mut count: HashMap<K, usize> = HashMap::new();
    for k in items {
        *count.entry(k).or_default() += 1;
    }
    let mut top: Vec<(K, usize)> = count.into_iter().collect();
    top.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    top
}

fn latest(k: &Known, folder: Option<&str>) -> Option<(String, u64, String)> {
    let runs = k.events.iter().filter(|e| e.cmd.is_some()).map(|e| (e.folder.clone(), e.at, format!("ran {}", e.cmd.clone().unwrap_or_default())));
    let asks = k.prompts.iter().map(|p| (p.folder.clone(), p.at, format!("asked {}", quote_clip(&p.text, 90))));
    runs.chain(asks).filter(|(f, _, _)| folder.is_none_or(|x| x == f)).max_by_key(|(_, at, _)| *at)
}

static QUESTIONS: std::sync::OnceLock<Matcher> = std::sync::OnceLock::new();

#[tauri::command]
pub(crate) async fn answer_here(app: AppHandle, query: String, folder: String, today: u64, made: Vec<(String, u64, String)>) -> Option<Answer> {
    let st = app.state::<App>();
    let (events, prompts) = (st.events.lock().unwrap().clone(), st.prompts.lock().unwrap().clone());
    off_main(move || {
        let mut folders: Vec<String> = events.iter().map(|e| e.folder.clone()).chain(prompts.iter().map(|p| p.folder.clone())).collect();
        folders.sort();
        folders.dedup();
        let images = pasted_images(&folders);
        let k = Known { now: now(), today, here: or_home(folder), folders, events, prompts, images, made };
        answer(QUESTIONS.get_or_init(questions), &query, &k)
    })
    .await
    .ok()
    .flatten()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clock::{HOUR_MS as H, MINUTE_MS};

    #[test]
    fn a_quoted_prompt_is_clipped_inside_its_quotes() {
        assert_eq!(quote_clip("fix the login page", 100), "\"fix the login page\"");
        assert_eq!(quote_clip("fix the login page", 7), format!("\"{}\"", shorten("fix the login page", 7)));
    }

    #[test]
    fn a_tally_counts_each_item_most_first_and_breaks_ties_alphabetically() {
        assert_eq!(tally(["b", "a", "c", "b", "a", "b"]), [("b", 3), ("a", 2), ("c", 1)]);
        assert_eq!(tally(["z", "y"]), [("y", 1), ("z", 1)]);
        assert!(tally(Vec::<&str>::new()).is_empty());
    }

    const NOW: u64 = 100 * DAY_MS;

    fn ev(at: u64, folder: &str, cmd: &str) -> Event {
        Event { at, folder: folder.into(), cmd: Some(cmd.into()) }
    }

    fn known() -> Known {
        Known {
            now: NOW,
            today: NOW - 5 * H,
            here: "/u/p/beta".into(),
            folders: vec!["/u/p/beta".into(), "/u/p/site".into()],
            events: vec![
                ev(NOW - 30 * H, "/u/p/beta", "cargo test"),
                ev(NOW - 29 * H, "/u/p/beta", "git status"),
                ev(NOW - 4 * H, "/u/p/beta", "git status"),
                ev(NOW - 2 * H, "/u/p/beta", "git push"),
                ev(NOW - H, "/u/p/site", "git status"),
                ev(NOW - 3 * MINUTE_MS, "/u/p/site", "npm run dev"),
            ],
            prompts: vec![
                Prompt { folder: "/u/p/beta".into(), text: "fix the tab bar".into(), at: NOW - 26 * H, ..Default::default() },
                Prompt { folder: "/u/p/site".into(), text: "look at /u/Downloads/report.pdf and summarise".into(), at: NOW - 3 * H, ..Default::default() },
                Prompt { folder: "/u/p/site".into(), text: "[Image #4] make the button blue".into(), at: NOW - 10 * MINUTE_MS, ..Default::default() },
            ],
            images: vec![("/tmp/c/site/s1/images/52.png".into(), NOW - 10 * MINUTE_MS, "/u/p/site".into())],
            made: vec![("/u/p/beta/dist/beta.zip".into(), NOW - H, "/u/p/beta".into())],
        }
    }

    fn says(q: &str) -> String {
        answer(&questions(), q, &known()).map(|a| a.text).unwrap_or_default()
    }

    #[test]
    fn common_questions_answer_from_this_mac() {
        assert!(says("what is the recent command i used").starts_with("npm run dev"), "{}", says("what is the recent command i used"));
        assert!(says("whats the last comand i ran").starts_with("npm run dev"));
        let today = says("what did i run today");
        assert!(today.contains("git push") && !today.contains("cargo test"), "{today}");
        assert!(says("what command do i use the most").starts_with("git status"));
        assert!(says("when did i last run git push").contains("2h ago"));
        assert!(says("did i run the tests").contains("cargo test"));
        assert!(says("what did i last ask claude").contains("make the button blue"));
        assert!(says("recent images i gave claude").contains("52.png"));
        assert!(says("which file did i give claude").contains("report.pdf"));
        assert!(says("what files did my commands make").contains("beta.zip"));
        assert!(says("where was i working").contains("site"));
        assert!(says("what did i do in beta").contains("git push"));
        assert!(says("what happened in this folder").contains("fix the tab bar"));
    }

    #[test]
    fn unseen_phrasings_still_land() {
        let m = questions();
        let cases = [
            ("what's the last thing i typed", "q.last_command"),
            ("the command i ran before this", "q.last_command"),
            ("show me what i ran today", "q.commands_today"),
            ("which commands do i use most often", "q.top_command"),
            ("what was my last prompt to claude", "q.last_prompt"),
            ("what did i ask the ai today", "q.prompts_today"),
            ("the screenshot i pasted earlier", "q.recent_images"),
            ("which files did i drag into claude", "q.recent_files"),
            ("what was i working on last", "q.last_folder"),
            ("which project have i worked on most", "q.top_folder"),
            ("catch me up on this repo", "q.folder_story"),
            ("when did i last run the build", "q.when_command"),
        ];
        let hit = cases.iter().filter(|(q, id)| m.pick(q).is_ok_and(|r| r.id == *id)).count();
        let miss: Vec<_> = cases.iter().filter(|(q, id)| !m.pick(q).is_ok_and(|r| r.id == *id)).collect();
        assert!(hit * 10 >= cases.len() * 9, "missed {miss:?}");
    }

    #[test]
    fn other_questions_are_left_alone() {
        let m = questions();
        for q in ["readme", "acme-corp","package.json", "how do i center a div", "what is rust", "why is my app slow", "explain this error", "draw a cat", "who wrote this code", "best pizza near me"] {
            assert!(answer(&m, q, &known()).is_none(), "{q} was answered");
        }
    }
}
