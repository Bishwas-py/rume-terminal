use crate::paths::name_of;
use crate::storage::activity::Event;
use serde::{Deserialize, Serialize};

pub fn task_items(events: &[Event]) -> Vec<Item> {
    let mut seen = std::collections::HashSet::new();
    events
        .iter()
        .rev()
        .filter(|e| !e.folder.is_empty())
        .filter_map(|e| Some((e, e.cmd.as_deref()?.trim())))
        .filter(|(e, c)| !c.is_empty() && seen.insert((e.folder.clone(), c.split_whitespace().collect::<Vec<_>>().join(" "))))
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

pub(crate) fn words(s: &str) -> Vec<String> {
    s.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(str::to_string).collect()
}

// ponytail: word stems, no embeddings; fastembed and sqlite-vec when meaning matters more than words.
pub fn search<'a>(items: &'a [Item], query: &str, limit: usize) -> Vec<&'a Item> {
    let q: Vec<String> = words(query).into_iter().filter(|w| w.len() > 2 && !FILLER.contains(&w.as_str())).collect();
    if q.is_empty() {
        return vec![];
    }
    let mut scored: Vec<(usize, &Item)> = items
        .iter()
        .map(|it| {
            let hay = words(&format!("{} {} {}", it.title, it.sub, it.folder));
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
