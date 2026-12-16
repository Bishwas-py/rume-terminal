use crate::intent::act::tokens;

pub const SETTINGS_SAYS: &[&str] = &[
    "default", "bigger text", "smaller text", "text size 15", "a bit see-through", "solid again",
    "night theme", "paper theme", "make it green", "light blue background",
    "hide the folders", "show the log", "turn off suggestions", "hide the prompt row", "turn off ai",
];

pub const COLORS:&[(&str, &str, &str)] = &[
    ("green", "#15281d", "#e3f3e6"), ("blue", "#121c2e", "#e4eefa"), ("navy", "#0c1430", "#e2e8f6"), ("red", "#2a1416", "#f8e4e4"),
    ("purple", "#1f1830", "#eee7f8"), ("pink", "#2b1724", "#f8e6ee"), ("orange", "#2b1d10", "#fbeedf"), ("yellow", "#29250f", "#fbf6dc"),
    ("teal", "#0f2626", "#e0f3f2"), ("gray", "#1f2124", "#eeeff1"), ("grey", "#1f2124", "#eeeff1"), ("brown", "#241a12", "#f3ebe1"),
    ("black", "#000000", "#000000"), ("white", "#ffffff", "#ffffff"), ("beige", "#2a2519", "#f5efe0"),
];

const DOING: &[&str] = &[
    "open", "run", "start", "stop", "kill", "restart", "install", "uninstall", "delete", "remove", "create", "make", "add", "push", "pull",
    "commit", "build", "deploy", "move", "rename", "copy", "clone", "fix", "update", "upgrade", "launch", "close", "show", "test", "format",
    "checkout", "switch", "merge", "rebase", "reset", "revert", "download", "upload", "zip", "unzip", "clean", "edit", "write", "generate",
];

pub fn imperative(text: &str) -> bool {
    let lower = text.trim().to_lowercase();
    let words: Vec<&str> = lower.split_whitespace().collect();
    let skip = words.iter().take_while(|w| ["please", "can", "could", "would", "you", "pls", "just", "now", "go", "and"].contains(w)).count();
    words.get(skip).is_some_and(|w| DOING.contains(w))
}

pub fn settings_patch(text: &str, now: &serde_json::Value, themes: &[String]) -> Option<serde_json::Value> {
    let ts: Vec<String> = tokens(&text.replace('-', " "));
    let has = |ws: &[&str]| ts.iter().any(|t| ws.contains(&t.as_str()));
    let joined = format!(" {} ", ts.join(" "));
    let number = ts.iter().find_map(|t| t.trim_end_matches(['%', 'x']).trim_end_matches('p').parse::<i64>().ok());
    let (off, on) = (has(&["hide", "off", "disable", "remove", "no", "stop", "without", "close"]), has(&["show", "on", "enable", "back", "open"]));
    if has(&["default", "defaults", "reset", "factory", "original"]) {
        return Some(serde_json::json!({"theme": "system", "bg": "", "see_through": 5, "font_size": 0, "font": ""}));
    }
    let mut patch = serde_json::Map::new();
    let light =has(&["light", "pale", "pastel", "soft"]);
    let named = COLORS.iter().find(|(n, _, _)| has(&[n])).map(|(_, dark, pale)| if light { *pale } else { *dark }.to_string());
    let hex = ts.iter().find(|t| t.starts_with('#') && matches!(t.len(), 4 | 7) && t[1..].chars().all(|c| c.is_ascii_hexdigit())).cloned();
    let bg = hex.or(named);
    if let Some(c) = &bg {
        patch.insert("bg".into(), c.as_str().into());
    }
    let mut by_len: Vec<&String> = themes.iter().collect();
    by_len.sort_by_key(|t| std::cmp::Reverse(t.len()));
    let theme = by_len.iter().find(|t| joined.contains(&format!(" {} ", t.to_lowercase().replace('-', " "))))
        .or_else(|| ["light", "dark"].iter().find(|m| bg.is_none() && has(&[m])).and_then(|m| by_len.iter().find(|t| t.to_lowercase().contains(m))));
    if let Some(t) = theme {
        patch.insert("theme".into(), t.as_str().into());
    }
    let bigger = has(&["bigger", "larger", "increase", "up", "in", "huge", "more"]);
    let smaller = has(&["smaller", "decrease", "tiny", "down", "out", "less"]);
    if has(&["text", "font", "size", "zoom", "letters", "bigger", "smaller", "larger"]) && !has(&["transparent", "see", "blur", "blurry", "glass"]) {
        let cur = now["font_size"].as_i64().filter(|n| *n > 0).unwrap_or(13);
        let size = number.filter(|n| (6..=40).contains(n)).or(if bigger { Some(cur + 2) } else if smaller { Some(cur - 2) } else { None });
        if let Some(s) = size {
            patch.insert("font_size".into(), s.clamp(8, 32).into());
        }
    }
    if has(&["transparent", "transparency", "translucent", "see", "blur", "blurry", "glass", "glassy", "opaque", "solid", "opacity"]) {
        let cur = now["see_through"].as_i64().unwrap_or(0);
        let v = if has(&["opaque", "solid"]) || (off && !on) { 0 } else if smaller { (cur - 15).max(0) } else { number.filter(|n| (0..=60).contains(n)).unwrap_or(cur + 15).min(60) };
        patch.insert("see_through".into(), v.into());
    }
    let flag = |patch: &mut serde_json::Map<String, serde_json::Value>, key: &str, words: &[&str]| {
        if has(words) && (on || off) {
            patch.insert(key.into(), (!off).into());
        }
    };
    flag(&mut patch, "folders", &["sidebar", "folders", "projects", "left"]);
    flag(&mut patch, "log", &["log", "notes", "right"]);
    flag(&mut patch, "suggest_on_open", &["suggestions", "suggest", "suggestion"]);
    flag(&mut patch, "prompt_row", &["row", "header"]);
    if has(&["tab", "tabs", "bar"]) {
        if has(&["combined", "combine", "one", "single", "together", "merged", "merge", "all"]) {
            patch.insert("combined_tabs".into(), true.into());
        } else if has(&["separate", "separated", "split", "apart", "each", "per"]) {
            patch.insert("combined_tabs".into(), false.into());
        }
    }
    let ai: Vec<&str> = std::iter::once("ai").chain(crate::agents::registry::ALL.iter().map(|h| h.bin)).collect();
    flag(&mut patch, "ai", &ai);
    (!patch.is_empty()).then_some(patch.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn requests_that_start_with_a_doing_word_are_tasks() {
        for t in ["open my recent file", "please delete the build folder", "kill port 3000", "Push this", "install deps", "can you run the tests"] {
            assert!(imperative(t), "{t}");
        }
        for t in ["what is my most recent change", "why is the build red", "how does open work", "opening hours", "the run went fine"] {
            assert!(!imperative(t), "{t}");
        }
    }

    #[test]
    fn bare_settings_words_are_settings_and_tasks_are_not() {
        let patch = |t: &str| settings_patch(t, &serde_json::json!({}), &[]).filter(|p| p.as_object().is_some_and(|o| !o.is_empty()));
        for t in ["yellow", "bigger text", "light blue", "hide the folders"] {
            assert!(patch(t).is_some(), "{t}");
        }
        for t in ["git push", "readme", "install deps"] {
            assert!(patch(t).is_none(), "{t}");
        }
    }

    #[test]
    fn settings_in_plain_words() {
        let now = serde_json::json!({"see_through": 0, "font_size": 0, "theme": "Midnight", "folders": true, "log": true, "suggest_on_open": true, "prompt_row": true});
        let themes = vec!["Midnight".to_string(), "Paper Light".to_string(), "Solar Dark".to_string()];
        let p = |s: &str| settings_patch(s, &now, &themes).map(|v| v.to_string());
        let real = ["system".to_string(), "night".to_string(), "paper".to_string(), "focus".to_string()];
        for say in SETTINGS_SAYS {
            assert!(settings_patch(say, &now, &real).is_some_and(|v| v.as_object().is_some_and(|o| !o.is_empty())), "{say} changes nothing");
        }
        let reset = Some(r#"{"bg":"","font":"","font_size":0,"see_through":5,"theme":"system"}"#.into());
        assert_eq!(p("default"), reset);
        assert_eq!(p("reset everything"), reset);
        assert_eq!(p("back to defaults please"), reset);
        assert_eq!(p("bigger text"), Some(r#"{"font_size":15}"#.into()));
        assert_eq!(p("make the font a bit smaller pls"), Some(r#"{"font_size":11}"#.into()));
        assert_eq!(p("text size 16"), Some(r#"{"font_size":16}"#.into()));
        assert_eq!(p("a bit see-through and blurry"), Some(r#"{"see_through":15}"#.into()));
        assert_eq!(p("make it solid again"), Some(r#"{"see_through":0}"#.into()));
        assert_eq!(p("switch to paper light"), Some(r#"{"theme":"Paper Light"}"#.into()));
        assert_eq!(p("light mode"), Some(r#"{"theme":"Paper Light"}"#.into()));
        assert_eq!(p("hide the sidebar"), Some(r#"{"folders":false}"#.into()));
        assert_eq!(p("show the log"), Some(r#"{"log":true}"#.into()));
        assert_eq!(p("turn off suggestions"), Some(r#"{"suggest_on_open":false}"#.into()));
        assert_eq!(p("make it green"), Some(r##"{"bg":"#15281d"}"##.into()));
        assert_eq!(p("light blue background please"), Some(r##"{"bg":"#e4eefa"}"##.into()));
        assert_eq!(p("background #203040"), Some(r##"{"bg":"#203040"}"##.into()));
        assert_eq!(p("turn off ai"), Some(r#"{"ai":false}"#.into()));
        assert_eq!(p("enable claude"), Some(r#"{"ai":true}"#.into()));
        assert_eq!(p("tab combined"), Some(r#"{"combined_tabs":true}"#.into()));
        assert_eq!(p("all sessions in one tab bar"), Some(r#"{"combined_tabs":true}"#.into()));
        assert_eq!(p("separate tabs"), Some(r#"{"combined_tabs":false}"#.into()));
        assert_eq!(p("tabs per project"), Some(r#"{"combined_tabs":false}"#.into()));
        assert_eq!(p("write me a song"), None);
    }
}
