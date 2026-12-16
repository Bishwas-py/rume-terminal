use crate::agents::sessions::{fresh_prompts, kept_sessions, recent_sessions, session_hits, usual_folders};
use crate::clock::now;
use crate::files::{project_files, rank_files};
use crate::paths::name_of;
use crate::short_text::one_line;
use crate::state::App;
use crate::storage::activity::Event;
use crate::system::process::off_main;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager, State};

#[tauri::command]
pub(crate) async fn palette_home(app: AppHandle, current: String) -> Result<Vec<Item>, ()> {
    let home = off_main(move || {
        let st = app.state::<App>();
        let prompts = st.prompts.lock().unwrap().clone();
        let kept = kept_sessions(&st);
        let mut items: Vec<Item> = recent_sessions(&kept, 4).into_iter().map(|(id, title, k)| {
            Item { kind: "session".into(), title, sub: format!("{} · {}", k.harness, name_of(&k.folder)), folder: k.folder.clone(), path: Some(id) }
        }).collect();
        let usual: Vec<Item> = usual_folders(&prompts, now(), 6).into_iter()
            .filter(|f| *f != current && !items.iter().any(|i| i.folder == *f))
            .take(3)
            .map(|f| Item { kind: "usual".into(), title: name_of(&f), sub: "you usually work here around now".into(), folder: f, path: None })
            .collect();
        items.extend(usual);
        items
    }).await;
    Ok(home.unwrap_or_default())
}

#[tauri::command]
pub(crate) async fn find(app: AppHandle, query: String, extra: Vec<Item>, kind: Option<String>, current: Option<String>) -> Result<Vec<Item>, ()> {
    off_main(move || find_now(&app.state::<App>(), query, extra, kind, current)).await.map_err(|_| ())
}

fn find_now(st: &State<App>, query: String, extra: Vec<Item>, kind: Option<String>, current: Option<String>) -> Vec<Item> {
    let code: Vec<Item> = match current.filter(|d| !d.is_empty() && kind.as_deref().is_none_or(|k| k == "file")) {
        Some(dir) => {
            let (root, files) = project_files(&dir);
            rank_files(&files, &query, if kind.is_some() { 30 } else { 5 })
                .into_iter()
                .map(|rel| Item { kind: "file".into(), title: name_of(&rel), sub: rel.clone(), folder: dir.clone(), path: Some(format!("{root}/{rel}")) })
                .collect()
        }
        None => Vec::new(),
    };
    let sessions: Vec<Item> = if kind.as_deref().is_none_or(|k| k == "session") {
        fresh_prompts(st);
        let kept = kept_sessions(st);
        session_hits(&st.prompts.lock().unwrap(), &kept, &query, 5).into_iter().map(|h| {
            let sub = [h.harness.as_str(), &name_of(&h.folder), &h.said].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · ");
            Item { kind: "session".into(), title: h.title.unwrap_or_else(|| h.said.clone()), sub, folder: h.folder, path: Some(h.session) }
        }).collect()
    } else { Vec::new() };
    let rest: Vec<Item> = find_in(st, query, extra, kind).into_iter().filter(|i| i.path.is_none() || !code.iter().any(|c| c.path == i.path)).collect();
    let mut all = code;
    all.extend(sessions);
    all.extend(rest);
    all
}

fn find_in(st: &State<App>, query: String, extra: Vec<Item>, kind: Option<String>) -> Vec<Item> {
    let mut items = extra;
    items.extend(task_items(&st.events.lock().unwrap()));
    find_items(items, &query, kind.as_deref())
}

fn find_items(mut items: Vec<Item>, query: &str, kind: Option<&str>) -> Vec<Item> {
    if let Some(k) = kind {
        items.retain(|i| i.kind == k);
        let q = query.trim().to_lowercase();
        if q.is_empty() {
            return items.into_iter().take(300).collect();
        }
        let mut hits: Vec<Item> = items.iter().filter(|i| i.title.to_lowercase().contains(&q)).cloned().collect();
        hits.sort_by_key(|i| !i.title.to_lowercase().starts_with(&q));
        if !hits.is_empty() {
            return hits.into_iter().take(40).collect();
        }
    }
    search(&items, query, if kind.is_some() { 40 } else { 12 }).into_iter().cloned().collect()
}

pub fn task_items(events: &[Event]) -> Vec<Item> {
    let mut seen = std::collections::HashSet::new();
    events
        .iter()
        .rev()
        .filter(|e| !e.folder.is_empty())
        .filter_map(|e| Some((e, e.cmd.as_deref()?.trim())))
        .filter(|(e, c)| !c.is_empty() && seen.insert((e.folder.clone(), one_line(c))))
        .map(|(e, c)| Item { kind: "task".into(), title: c.into(), sub: name_of(&e.folder), folder: e.folder.clone(), path: None })
        .collect()
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Item {
    pub kind: String,
    pub title: String,
    pub sub: String,
    pub folder: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
}

pub(crate) const FILLER: &[&str] = &[
    "the", "and", "about", "find", "recently", "had", "convo", "conversation", "making", "made", "that", "was", "where",
    "what", "did", "for", "with", "this", "those", "some", "talked", "worked", "remember", "something", "show",
];

pub(crate) fn stem(w: &str) -> &str {
    for s in ["ing", "ers", "er", "es", "ed", "s"] {
        if let Some(r) = w.strip_suffix(s) {
            if r.len() >= 3 {
                return r;
            }
        }
    }
    w
}

pub(crate) fn search_words(s: &str) -> Vec<String> {
    s.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(str::to_string).collect()
}

// ponytail: word stems, no embeddings; fastembed and sqlite-vec when meaning matters more than words.
pub fn search<'a>(items: &'a [Item], query: &str, limit: usize) -> Vec<&'a Item> {
    let q: Vec<String> = search_words(query).into_iter().filter(|w| w.len() > 2 && !FILLER.contains(&w.as_str())).collect();
    if q.is_empty() {
        return vec![];
    }
    let mut scored: Vec<(usize, &Item)> = items
        .iter()
        .map(|it| {
            let hay = search_words(&format!("{} {} {}", it.title, it.sub, it.folder));
            let n = q.iter().filter(|w| hay.iter().any(|h| h == *w || stem(h) == stem(w))).count();
            (n, it)
        })
        .filter(|(n, _)| *n > 0)
        .collect();
    scored.sort_by(|a, b| b.0.cmp(&a.0));
    scored.into_iter().take(limit).map(|(_, it)| it).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_kind_filter_lists_its_items_and_puts_title_prefix_matches_first() {
        let it = |k: &str, t: &str| Item { kind: k.into(), title: t.into(), sub: String::new(), folder: "/p/a".into(), path: None };
        let items = vec![it("file", "app/login.ts"), it("task", "npm run login"), it("file", "login.svelte"), it("file", "readme.md")];
        let titles = |v: Vec<Item>| v.into_iter().map(|i| i.title).collect::<Vec<_>>();
        assert_eq!(titles(find_items(items.clone(), " ", Some("file"))), ["app/login.ts", "login.svelte", "readme.md"]);
        assert_eq!(titles(find_items(items.clone(), "LOGIN", Some("file"))), ["login.svelte", "app/login.ts"]);
        assert!(find_items(items.clone(), "nothing here", Some("file")).is_empty());
        assert_eq!(titles(find_items(items, "login", None)).len(), 3);
    }

    #[test]
    fn task_items_are_past_commands_newest_first_once_per_folder() {
        let e = |at, folder: &str, cmd: Option<&str>| Event { at, folder: folder.into(), cmd: cmd.map(Into::into) };
        let events = vec![
            e(1, "/p/a", Some("npm run deploy")), e(2, "/p/b", Some("npm run deploy")), e(3, "/p/a", None),
            e(4, "/p/a", Some("npm  run deploy")), e(5, "", Some("ls")), e(6, "/p/b", Some("  ")),
        ];
        let items = task_items(&events);
        assert_eq!(items.iter().map(|i| (i.title.as_str(), i.folder.as_str())).collect::<Vec<_>>(), vec![("npm  run deploy", "/p/a"), ("npm run deploy", "/p/b")]);
        assert!(items.iter().all(|i| i.kind == "task" && i.sub == name_of(&i.folder)));
    }

    #[test]
    fn search_ranks_by_matched_words_and_ignores_filler() {
        let it = |k: &str, t: &str, f: &str| Item { kind: k.into(), title: t.into(), sub: String::new(), folder: f.into(), path: None };
        let items = vec![
            it("prompt", "fix the tracing paper tutorial", "airpad"),
            it("prompt", "add multiplayer sync for the racing game", "pact-racers"),
            it("folder", "pact-racers", "pact-racers"),
        ];
        let r = search(&items, "i recently had a convo about making a multiplayer racing game, find me", 10);
        assert_eq!(r[0].folder, "pact-racers");
        assert_eq!(r[0].kind, "prompt");
        assert!(r.iter().all(|i| i.folder != "airpad"));
        assert!(search(&items, "the a me", 10).is_empty());
    }

}
