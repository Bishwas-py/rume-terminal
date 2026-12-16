use crate::os::{is_abs, slash, Slash};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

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

pub fn one_line(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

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

const ICONS: &[&str] = &[
    "icon.png", "src-tauri/icons/icon.png", "icons/icon.png", "icons/icon-128.png", "store/icon.png",
    "static/favicon.png", "public/favicon.png", "favicon.png", "static/favicon.svg", "public/favicon.svg", "app/icon.png",
    "logo.png", "static/logo.png", "public/logo.png", "assets/logo.png", "logo.svg",
];

fn icon_here(dir: &Path) -> Option<PathBuf> {
    if let Some(p) = ICONS.iter().map(|c| dir.join(c)).find(|p| p.is_file()) {
        return Some(p);
    }
    std::fs::read_dir(dir.join("Assets.xcassets/AppIcon.appiconset"))
        .ok()?
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "png"))
        .max_by_key(|p| std::fs::metadata(p).map(|m| m.len()).unwrap_or(0))
}

pub fn find_icon(dir: &Path) -> Option<PathBuf> {
    let mut level = vec![dir.to_path_buf()];
    for _ in 0..if is_project(dir) { 3 } else { 1 } {
        let mut found: Vec<PathBuf> = level.iter().filter_map(|d| icon_here(d)).collect();
        if !found.is_empty() {
            found.sort();
            return found.into_iter().next();
        }
        level = level
            .iter()
            .flat_map(|d| subdirs(d))
            .filter(|p| !IGNORED_DIRS.contains(&p.file_name().and_then(|n| n.to_str()).unwrap_or("")))
            .take(300)
            .collect();
    }
    None
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Child {
    pub path: String,
    pub name: String,
    pub at: u64,
    pub icon: Option<String>,
}

const MARKERS: &[&str] = &[
    ".git", "package.json", "Cargo.toml", "pyproject.toml", "go.mod", "project.godot", "Package.swift", "composer.json",
    "Gemfile", "pom.xml", "requirements.txt", "manifest.json",
];

pub fn is_project(dir: &Path) -> bool {
    MARKERS.iter().any(|m| dir.join(m).exists())
}

fn subdirs(dir: &Path) -> impl Iterator<Item = PathBuf> {
    std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| {
        p.is_dir() && !p.file_name().and_then(|n| n.to_str()).unwrap_or(".").starts_with('.')
    })
}

const USUAL_ROOTS: &[&str] = &[
    "Projects", "projects", "Developer", "developer", "dev", "Dev", "code", "Code", "src", "repos", "Repos", "git", "GitHub",
    "workspace", "Workspace", "work", "Work", "Sites", "Documents/GitHub", "Documents/Projects", "Documents/Code", "go/src", "source/repos",
];

pub fn common_roots(home: &Path) -> Vec<PathBuf> {
    let mut seen = std::collections::HashSet::new();
    USUAL_ROOTS.iter().map(|n| home.join(n)).filter(|p| is_root(p, home))
        .filter(|p| crate::os::file_key(p).is_some_and(|id| seen.insert(id))).collect()
}

pub fn all_projects(roots: &[&Path], known: &[String]) -> Vec<Child> {
    let mut seen = std::collections::HashSet::new();
    let child = |p: PathBuf| Child {
        name: p.file_name().unwrap_or_default().to_string_lossy().into(),
        icon: find_icon(&p).map(|i| i.slash()),
        at: mtime(&p),
        path: p.slash(),
    };
    let found = roots.iter().flat_map(|r| subdirs(r).filter(|p| is_project(p)));
    let known = known.iter().map(PathBuf::from).filter(|p| p.is_dir());
    found.chain(known).filter(|p| seen.insert(p.clone())).map(child).collect()
}

pub fn first_folders(events: &[Event], chats: &[(String, u64)], home: &Path, limit: usize) -> Vec<String> {
    let mut latest: HashMap<&str, u64> = HashMap::new();
    let worked = events.iter().map(|e| (e.folder.as_str(), e.at)).chain(chats.iter().map(|(f, at)| (f.as_str(), *at)));
    for (folder, at) in worked.filter(|(f, _)| !f.is_empty()) {
        let last = latest.entry(folder).or_default();
        *last = (*last).max(at);
    }
    let mut found: Vec<(&str, u64)> = latest.into_iter()
        .filter(|(f, _)| { let p = Path::new(f); p != home && p.is_dir() && is_project(p) && !is_root(p, home) })
        .collect();
    found.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
    found.into_iter().take(limit).map(|(f, _)| f.to_string()).collect()
}

pub fn project_count(dir: &Path) -> usize {
    subdirs(dir).filter(|p| is_project(p)).count()
}

pub fn is_root(dir: &Path, home: &Path) -> bool {
    dir == home || (!is_project(dir) && subdirs(dir).filter(|p| is_project(p)).take(3).count() >= 3)
}

fn mtime(p: &Path) -> u64 {
    std::fs::metadata(p)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}


#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Event {
    pub at: u64,
    pub folder: String,
    pub cmd: Option<String>,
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
        if *at > 0 && last_at > 0 && at.saturating_sub(last_at) > 30 * 60_000 {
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

pub fn cap_about(s: &str, max: usize) -> String {
    let line = s.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("");
    let line = line.trim_matches(|c: char| c == '"' || c == '\'' || c == '.').to_lowercase();
    if line == "none" {
        return String::new();
    }
    let mut out = String::new();
    for w in line.split_whitespace() {
        let next = if out.is_empty() { w.len() } else { out.len() + 1 + w.len() };
        if next > max {
            break;
        }
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(w);
    }
    out
}

pub const ABOUT_MAX: usize = 32;

pub fn describe(dir: &Path) -> String {
    let read = |f: &str| std::fs::read_to_string(dir.join(f)).unwrap_or_default();
    let found = package_json(dir).and_then(|v| v["description"].as_str().map(String::from))
        .or_else(|| toml_field(&read("Cargo.toml"), "description"))
        .or_else(|| toml_field(&read("pyproject.toml"), "description"))
        .filter(|s| !s.trim().is_empty())
        .or_else(|| {
            let readme = ["README.md", "readme.md"].iter().map(|f| read(f)).find(|s| !s.trim().is_empty())?;
            let lines: Vec<&str> = readme.lines().map(str::trim).collect();
            let mut fenced = false;
            lines.iter().enumerate().find(|(i, l)| {
                if l.starts_with("```") || l.starts_with("~~~") {
                    fenced = !fenced;
                    return false;
                }
                let underlined = lines.get(i + 1).is_some_and(|n| n.len() >= 3 && (n.chars().all(|c| c == '=') || n.chars().all(|c| c == '-')));
                !fenced && !underlined && !l.is_empty() && !l.starts_with(['#', '!', '[', '<', '`', '|', '>', '-', '*', '='])
            }).map(|(_, l)| l.to_string())
        })
        .unwrap_or_default();
    let cut = [". ", ", ", " - ", ": "].iter().filter_map(|p| found.find(p)).min().unwrap_or(found.len());
    cap_about(&found[..cut], ABOUT_MAX)
}

pub fn git_brief(porcelain_branch: &str) -> Option<(String, usize, usize)> {
    let mut lines = porcelain_branch.lines();
    let head = lines.next()?.strip_prefix("## ")?;
    let branch = head.split("...").next().unwrap_or(head).split(' ').next().unwrap_or("").to_string();
    let ahead = head.split("[ahead ").nth(1).and_then(|s| s.split([']', ',']).next()?.trim().parse().ok()).unwrap_or(0);
    Some((branch, lines.filter(|l| !l.trim().is_empty()).count(), ahead))
}

pub fn ago(now_ms: u64, at: u64) -> String {
    match now_ms.saturating_sub(at) / 1000 {
        0..60 => "just now".into(),
        s @ 60..3600 => format!("{}m ago", s / 60),
        s @ 3600..86400 => format!("{}h ago", s / 3600),
        s => format!("{}d ago", s / 86400),
    }
}

pub fn fact_line(git: Option<(String, usize, usize)>, last: Option<(&str, u64)>, now_ms: u64) -> String {
    let mut parts = Vec::new();
    if let Some((_, dirty, _)) = &git {
        parts.push(if *dirty == 0 { "clean".to_string() } else { format!("{dirty} uncommitted") });
    }
    if let Some((_, _, ahead @ 1..)) = &git {
        parts.push(format!("{ahead} unpushed"));
    }
    if let Some((cmd, at)) = last {
        parts.push(format!("ran {cmd} {}", ago(now_ms, at)));
    }
    if let Some((branch, _, _)) = git.filter(|g| !g.0.is_empty()) {
        parts.push(branch);
    }
    parts.join(" · ")
}

pub fn project_id(dir: &Path) -> Option<String> {
    let read = |f: &str| std::fs::read_to_string(dir.join(f)).ok();
    read(".git/config")
        .and_then(|c| c.split("[remote \"origin\"]").nth(1).and_then(|s| toml_field(s, "url")))
        .or_else(|| package_json(dir)?["name"].as_str().map(|n| format!("package.json:{n}")))
        .or_else(|| read("go.mod").and_then(|t| t.lines().find_map(|l| l.strip_prefix("module ").map(|m| format!("go.mod:{}", m.trim())))))
        .or_else(|| toml_field(&read("Cargo.toml")?, "name").map(|n| format!("Cargo.toml:{n}")))
        .or_else(|| toml_field(&read("pyproject.toml")?, "name").map(|n| format!("pyproject.toml:{n}")))
        .filter(|s| !s.is_empty() && !s.ends_with(':'))
}

const SKIP_WALK: &[&str] = &["Library", "AppData", "node_modules", "target", "Applications", "vendor", "dist", "build", "Pictures", "Music", "Movies"];

// ponytail: walks four levels under home for a folder of the same name; a deeper reorganization falls back to "find it".
pub fn find_moved(old: &Path, id: Option<&str>, home: &Path, taken: &[String]) -> Option<PathBuf> {
    if !old.starts_with(home) {
        return None;
    }
    let name = old.file_name()?;
    let mut hits = Vec::new();
    let mut stack = vec![(home.to_path_buf(), 0)];
    while let Some((dir, depth)) = stack.pop() {
        for p in subdirs(&dir) {
            let n = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
            if SKIP_WALK.contains(&n) {
                continue;
            }
            if p.file_name() == Some(name) && p != old && is_project(&p) && !taken.iter().any(|t| Path::new(t) == p) &&id.is_none_or(|want| project_id(&p).as_deref() == Some(want)) {
                hits.push(p.clone());
            } else if depth < 3 && !is_project(&p) {
                stack.push((p, depth + 1));
            }
        }
    }
    (hits.len() == 1).then(|| hits.remove(0))
}

pub fn relink_lines(text: &str, old: &str, new: &str) -> String {
    text.lines().map(|l| match serde_json::from_str::<serde_json::Value>(l) {
        Ok(mut v) if v["folder"] == old => {
            v["folder"] = new.into();
            v.to_string()
        }
        _ => l.to_string(),
    }).map(|l| l + "\n").collect()
}

pub fn nearest_dir(p: &Path) -> PathBuf {
    p.ancestors().find(|a| a.is_dir()).unwrap_or(Path::new("/")).to_path_buf()
}

pub fn pick_git(candidates: &[PathBuf], exists: impl Fn(&Path) -> bool) -> Option<PathBuf> {
    candidates.iter().find(|p| exists(p)).cloned()
}

pub fn peek_text(bytes: &[u8], max_lines: usize) -> Option<String> {
    if bytes[..bytes.len().min(8192)].contains(&0) {
        return None;
    }
    Some(String::from_utf8_lossy(bytes).lines().take(max_lines).collect::<Vec<_>>().join("\n"))
}

type Rgb = [u8; 3];

fn hex(s: &str) -> Option<Rgb> {
    let s = s.trim().trim_matches(['"', '\'']);
    let s = s.strip_prefix('#').or_else(|| s.strip_prefix("0x")).unwrap_or(s);
    if s.len() == 3 && s.chars().all(|c| c.is_ascii_hexdigit()) {
        let d = |i: usize| u8::from_str_radix(&s[i..=i], 16).ok().map(|v| v * 17);
        return Some([d(0)?, d(1)?, d(2)?]);
    }
    if s.len() < 6 || !s.is_char_boundary(6) {
        return None;
    }
    let ch = |i: usize| u8::from_str_radix(&s[i..i + 2], 16).ok();
    Some([ch(0)?, ch(2)?, ch(4)?])
}

#[derive(Default)]
struct Palette {
    bg: Option<Rgb>,
    fg: Option<Rgb>,
    sel: Option<Rgb>,
    cursor: Option<Rgb>,
    green: Option<Rgb>,
    blue: Option<Rgb>,
}

fn palette_of(text: &str) -> Palette {
    let mut p = Palette::default();
    if text.contains("<plist") {
        let real = |block: &str, k: &str| -> Option<u8> {
            let v = block.split(&format!("<key>{k} Component</key>")).nth(1)?.split("<real>").nth(1)?.split("</real>").next()?;
            Some((v.trim().parse::<f64>().ok()?.clamp(0.0, 1.0) * 255.0).round() as u8)
        };
        let color = |name: &str| -> Option<Rgb> {
            let block = text.split(&format!("<key>{name}</key>")).nth(1)?.split("</dict>").next()?;
            Some([real(block, "Red")?, real(block, "Green")?, real(block, "Blue")?])
        };
        (p.bg, p.fg, p.sel, p.cursor, p.green, p.blue) =
            (color("Background Color"), color("Foreground Color"), color("Selection Color"), color("Cursor Color"), color("Ansi 2 Color"), color("Ansi 4 Color"));
    } else if text.trim_start().starts_with('{') {
        let clean: String = text.lines().filter(|l| !l.trim_start().starts_with("//")).collect::<Vec<_>>().join("\n");
        let clean = clean.split(',').enumerate().fold(String::new(), |mut out, (i, part)| {
            if i > 0 && !part.trim_start().starts_with(['}', ']']) {
                out.push(',');
            }
            out.push_str(part);
            out
        });
        let v: serde_json::Value = serde_json::from_str(&clean).unwrap_or_default();
        let c = |keys: &[&str]| keys.iter().find_map(|k| v["colors"][*k].as_str().and_then(hex));
        p.bg = c(&["terminal.background", "editor.background"]);
        p.fg = c(&["terminal.foreground", "editor.foreground"]);
        p.sel = c(&["terminal.selectionBackground", "editor.selectionBackground"]);
        p.cursor = c(&["terminalCursor.foreground", "editorCursor.foreground"]);
        p.green = c(&["terminal.ansiGreen"]);
        p.blue = c(&["terminal.ansiBlue"]);
    } else {
        let mut section = String::new();
        for line in text.lines().map(str::trim) {
            if line.starts_with('[') {
                section = line.trim_matches(['[', ']']).to_string();
                continue;
            }
            let Some((k, v)) = line.split_once('=') else { continue };
            let (k, v) = (k.trim(), v.trim());
            let slot = match (section.as_str(), k) {
                ("" | "colors.primary", "background") => &mut p.bg,
                ("" | "colors.primary", "foreground") => &mut p.fg,
                ("", "selection-background") | ("colors.selection", "background") => &mut p.sel,
                ("", "cursor-color") | ("colors.cursor", "cursor") => &mut p.cursor,
                ("colors.normal", "green") => &mut p.green,
                ("colors.normal", "blue") => &mut p.blue,
                ("", "palette") => match v.split_once('=') {
                    Some(("2", c)) if p.green.is_none() => { p.green = hex(c); continue }
                    Some(("4", c)) if p.blue.is_none() => { p.blue = hex(c); continue }
                    _ => continue,
                },
                _ => continue,
            };
            if slot.is_none() {
                *slot = hex(v);
            }
        }
    }
    p
}

pub fn theme_from(name: &str, text: &str) -> Option<String> {
    let p = palette_of(text);
    let (bg, fg) = (p.bg?, p.fg?);
    let mix = |a: Rgb, b: Rgb, t: f64| -> String {
        let c = |i: usize| (a[i] as f64 + (b[i] as f64 - a[i] as f64) * t).round() as u8;
        format!("#{:02x}{:02x}{:02x}", c(0), c(1), c(2))
    };
    let h = |c: Rgb| mix(c, c, 0.0);
    let dark = (0.2126 * bg[0] as f64 + 0.7152 * bg[1] as f64 + 0.0722 * bg[2] as f64) / 255.0 < 0.5;
    let accent = p.blue.or(p.cursor).unwrap_or(fg);
    let sel = mix(bg, fg, 0.12);
    Some(format!(
        "/* {name}, imported. */\n:root {{\n  color-scheme: {};\n  --bg: {}; --side: {}; --line: {}; --text: {}; --dim: {};\n  --soft: {}; --sel: {}; --accent: {}; --onaccent: {}; --ok: {}; --shade: {};\n  --term-sel: {};\n}}\n",
        if dark { "dark" } else { "light" },
        h(bg), mix(bg, fg, 0.04), mix(bg, fg, 0.16), h(fg), mix(fg, bg, 0.45),
        mix(bg, fg, 0.07), sel, h(accent), h(bg), h(p.green.unwrap_or(accent)),
        if dark { "rgba(0, 0, 0, 0.6)" } else { "rgba(0, 0, 0, 0.25)" },
        p.sel.map(h).unwrap_or_else(|| sel.clone()),
    ))
}

pub fn path_slug(folder: &str) -> String {
    folder.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' { c } else { '-' }).collect()
}

pub fn named_folder(answer: &str, folders: &[String]) -> Option<String> {
    let said = answer.to_lowercase();
    folders.iter()
        .filter_map(|f| said.find(&name_of(f).to_lowercase()).map(|at| (at, f)))
        .min_by_key(|(at, _)| *at)
        .map(|(_, f)| f.clone())
}

pub fn run_key(folder: &str, cmd: &str) -> String {
    format!("{} :: {}", folder.trim_end_matches('/'), cmd.split_whitespace().collect::<Vec<_>>().join(" "))
}

pub fn bare_command(reply: &str) -> String {
    reply.lines().filter(|l| !l.trim_start().starts_with("```"))
        .map(|l| l.trim().strip_prefix("$ ").unwrap_or(l.trim()))
        .collect::<Vec<_>>().join("\n").trim().to_string()
}

pub fn repo_in(text: &str) -> Option<(String, String)> {
    const HOSTS: [&str; 3] = ["github.com", "gitlab.com", "bitbucket.org"];
    text.split_whitespace().find_map(|w| {
        let url = w.trim_end_matches(['/', '.', ',', ')']);
        let ssh = url.starts_with("git@");
        let rest = if ssh { url.split_once(':')?.1 } else { url.strip_prefix("https://").or_else(|| url.strip_prefix("http://"))? };
        if !ssh && !HOSTS.iter().any(|h| rest.starts_with(h)) {
            return None;
        }
        let parts: Vec<&str> = rest.split('/').filter(|p| !p.is_empty()).collect();
        if parts.len() < if ssh { 2 } else { 3 } {
            return None;
        }
        let name = parts.last()?.trim_end_matches(".git");
        (!name.is_empty()).then(|| (url.to_string(), name.to_string()))
    })
}


fn strip_escapes(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut it = s.chars().peekable();
    while let Some(c) = it.next() {
        if c != '\x1b' {
            out.push(c);
            continue;
        }
        match it.next() {
            Some('[') => while let Some(c) = it.next() { if ('@'..='~').contains(&c) { break; } },
            Some(']') => while let Some(c) = it.next() { if c == '\x07' || (c == '\x1b' && it.next_if_eq(&'\\').is_some()) { break; } },
            _ => {}
        }
        out.push(' ');
    }
    out
}

pub fn rank_files(files: &[(String, u64)], query: &str, limit: usize) -> Vec<String> {
    let q = query.trim().to_lowercase();
    let words: Vec<&str> = q.split_whitespace().collect();
    if words.is_empty() {
        return Vec::new();
    }
    let mut hits: Vec<(u8, u64, &String)> = files
        .iter()
        .filter_map(|(p, at)| {
            let path = p.to_lowercase();
            if !words.iter().all(|w| path.contains(w)) {
                return None;
            }
            let name = path.rsplit('/').next().unwrap_or(&path);
            let stem = name.split('.').next().unwrap_or(name);
            let tier = if stem == q { 3 } else if words.iter().all(|w| name.contains(w)) { 2 } else { 1 };
            Some((tier, *at, p))
        })
        .collect();
    hits.sort_by_key(|&(tier, at, _)| std::cmp::Reverse((tier, at)));
    hits.into_iter().take(limit).map(|h| h.2.clone()).collect()
}

pub fn printed_paths(text: &str) -> Vec<String> {
    let clean = strip_escapes(text);
    let mut out: Vec<String> = Vec::new();
    for word in clean.split(|c: char| c.is_whitespace() || "`'\"()[]<>,".contains(c)) {
        let word = word.trim_end_matches(['.', ':', ';', '!', '?']);
        if !(is_abs(word) || word.starts_with("~/")) {
            continue;
        }
        let word = &slash(word);
        let last = word.rsplit('/').next().unwrap_or("");
        let ext = last.rsplit_once('.').map(|(stem, ext)| (stem, ext));
        if !matches!(ext, Some((stem, ext)) if !stem.is_empty() && (1..=5).contains(&ext.len()) && ext.chars().all(|c| c.is_ascii_alphanumeric())) {
            continue;
        }
        if !out.iter().any(|p| p == word) {
            out.push(word.to_string());
        }
    }
    out
}

pub fn shared_parents<S: AsRef<str>>(paths: &[S]) -> Vec<String> {
    let mut count: Vec<(String, usize)> = Vec::new();
    for p in paths {
        let Some(parent) = Path::new(p.as_ref()).parent() else { continue };
        let parent = parent.slash();
        match count.iter_mut().find(|(f, _)| *f == parent) {
            Some(c) => c.1 += 1,
            None => count.push((parent, 1)),
        }
    }
    count.retain(|(_, n)| *n >= 2);
    count.sort_by(|a, b| b.1.cmp(&a.1));
    count.into_iter().map(|(f, _)| f).collect()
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

pub fn category(dir: &Path) -> &'static str {
    let has = |f: &str| dir.join(f).exists();
    let read = |f: &str| std::fs::read_to_string(dir.join(f)).unwrap_or_default();
    const WEB: &[&str] = &["@sveltejs/kit", "svelte", "next", "react", "vue", "vite", "astro", "nuxt", "@angular/core"];
    if read("manifest.json").contains("manifest_version") {
        return "extension";
    }
    if has("project.godot") {
        return "game";
    }
    if has("Package.swift") || subdirs(dir).any(|d| d.extension().is_some_and(|e| e == "xcodeproj")) {
        return "apple";
    }
    if let Ok(pkg) = serde_json::from_str::<serde_json::Value>(&read("package.json")) {
        let deps = ["dependencies", "devDependencies"].iter().filter_map(|k| pkg[k].as_object()).flat_map(|o| o.keys()).any(|k| WEB.contains(&k.as_str()));
        return if deps { "web" } else if pkg.get("bin").is_some() { "cli" } else { "package" };
    }
    if has("Cargo.toml") {
        return if has("src/main.rs") { "cli" } else { "package" };
    }
    if has("go.mod") || has("pyproject.toml") || has("requirements.txt") || has("composer.json") || has("Gemfile") || has("pom.xml") {
        return "server";
    }
    let md = std::fs::read_dir(dir).into_iter().flatten().flatten().filter(|e| e.path().extension().is_some_and(|x| x == "md")).count();
    if md >= 2 || has("skills") {
        return "notes";
    }
    "folder"
}

fn package_json(dir: &Path) -> Option<serde_json::Value> {
    serde_json::from_str(&std::fs::read_to_string(dir.join("package.json")).ok()?).ok()
}

fn package_manager(dir: &Path) -> &'static str {
    let has = |f: &str| dir.join(f).exists();
    if has("bun.lock") || has("bun.lockb") { "bun" } else if has("pnpm-lock.yaml") { "pnpm" } else if has("yarn.lock") { "yarn" } else { "npm" }
}

fn has_compose(dir: &Path) -> bool {
    ["compose.yaml", "compose.yml", "docker-compose.yml", "docker-compose.yaml"].iter().any(|f| dir.join(f).is_file())
}

fn make_targets(dir: &Path) -> Vec<String> {
    let make = std::fs::read_to_string(dir.join("Makefile")).unwrap_or_default();
    make.lines().filter_map(|l| l.split_once(':').map(|(t, _)| t))
        .filter(|t| !t.is_empty() && !t.starts_with(['.', '\t', ' ', '#']) && !t.contains(['$', '=', '%']))
        .map(|t| t.trim().to_string()).collect()
}

fn toml_field(text: &str, key: &str) -> Option<String> {
    text.lines().find_map(|l| l.trim().strip_prefix(key)?.trim_start().strip_prefix('=').map(|v| v.trim().trim_matches('"').to_string()))
}

pub fn project_hints(dir: &Path) -> Vec<String> {
    let mut out = Vec::new();
    let scripts = package_json(dir);
    if let Some(obj) = scripts.as_ref().and_then(|v| v["scripts"].as_object()) {
        let run = match package_manager(dir) { pm @ ("pnpm" | "yarn") => pm.to_string(), pm => format!("{pm} run") };
        let rank = |n: &str| ["dev", "start", "test", "build"].iter().position(|p| *p == n).unwrap_or(9);
        let mut names: Vec<&String> = obj.keys().collect();
        names.sort_by_key(|n| (rank(n), n.as_str()));
        out.extend(names.into_iter().take(4).map(|n| format!("{run} {n}")));
    }
    if dir.join("Cargo.toml").is_file() {
        if dir.join("src/main.rs").is_file() {
            out.push("cargo run".into());
        }
        out.push("cargo test".into());
    }
    out.extend(make_targets(dir).into_iter().take(3).map(|t| format!("make {t}")));
    if has_compose(dir) {
        out.push("docker compose up -d".into());
    }
    if dir.join(".git").exists() {
        out.push("git status".into());
    }
    out
}

pub fn project_tools(dir: &Path) -> HashMap<String, String> {
    let mut t: HashMap<String, String> = HashMap::new();
    let has = |f: &str| dir.join(f).exists();
    if let Some(pkg) = package_json(dir) {
        let pm = package_manager(dir);
        t.insert("install".into(), format!("{pm} install"));
        let scripts = pkg["scripts"].as_object().cloned().unwrap_or_default();
        for (kind, names) in [("run", &["dev", "start", "serve", "preview"][..]), ("build", &["build"]), ("test", &["test"]), ("lint", &["lint", "check", "typecheck", "format"])] {
            if let Some(n) = names.iter().find(|n| scripts.contains_key(**n)) {
                t.insert(kind.into(), format!("{pm} run {n}"));
            }
        }
    }
    let lang: &[(&str, [&str; 5])] = &[
        ("Cargo.toml", ["cargo run", "cargo build", "cargo test", "cargo clippy", "cargo fetch"]),
        ("go.mod", ["go run .", "go build ./...", "go test ./...", "go vet ./...", "go mod download"]),
        ("Package.swift", ["swift run", "swift build", "swift test", "", "swift package resolve"]),
    ];
    for (_, cmds) in lang.iter().filter(|(m, _)| has(m)) {
        for (kind, c) in ["run", "build", "test", "lint", "install"].iter().zip(cmds).filter(|(_, c)| !c.is_empty()) {
            t.entry(kind.to_string()).or_insert_with(|| c.to_string());
        }
    }
    if has("manage.py") {
        t.entry("run".into()).or_insert("python3 manage.py runserver".into());
    }
    if has("requirements.txt") {
        t.entry("install".into()).or_insert("pip3 install -r requirements.txt".into());
    }
    if has("pyproject.toml") || has("pytest.ini") {
        t.entry("test".into()).or_insert("python3 -m pytest".into());
    }
    for target in make_targets(dir).into_iter().filter(|m| ["run", "build", "test", "lint", "install"].contains(&m.as_str())) {
        t.entry(target.clone()).or_insert(format!("make {target}"));
    }
    if has_compose(dir) {
        t.entry("run".into()).or_insert("docker compose up -d".into());
    }
    t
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

const SECRET_VARS: &[&str] = &["KEY", "TOKEN", "SECRET", "PASSWORD", "PASS"];

fn has_creds(w: &str) -> bool {
    let in_url = w.split_once("://").and_then(|(_, r)| r.split('/').next()).is_some_and(|auth| auth.split_once('@').is_some_and(|(u, _)| u.contains(':')));
    let in_var = w.split_once('=').is_some_and(|(k, _)| SECRET_VARS.iter().any(|s| k.ends_with(s)));
    in_url || in_var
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
    let norm = |c: &str| c.split_whitespace().collect::<Vec<_>>().join(" ");
    let prev = prev.map(norm);
    let rank = |own: bool| {
        let mut score: std::collections::HashMap<String, (f64, u32)> = std::collections::HashMap::new();
        let mut before: std::collections::HashMap<&str, Option<String>> = std::collections::HashMap::new();
        for e in events {
            let c = e.cmd.as_deref().map(norm);
            let last = before.insert(e.folder.as_str(), c.clone());
            let Some(c) = c else { continue };
            if (e.folder == folder) != own || !worth(&c, &e.folder) {
                continue;
            }
            let fits = match &prev {
                None => matches!(last, None | Some(None)),
                Some(p) => last.as_ref().and_then(|l| l.as_deref()) == Some(p.as_str()),
            };
            let age = now.saturating_sub(e.at) as f64 / 86_400_000.0;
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

const IGNORED_DIRS: &[&str] = &["node_modules", "target", "__pycache__", "DerivedData", "Pods", "venv"];

pub fn is_ignored(rel: &Path) -> bool {
    let name = rel.file_name().and_then(|n| n.to_str()).unwrap_or("");
    rel.components().any(|c| {
        let c = c.as_os_str().to_str().unwrap_or("");
        c.starts_with('.') || IGNORED_DIRS.contains(&c)
    }) || name.ends_with(".swp") || name.ends_with('~') || name.ends_with(".tmp")
}

pub fn kind_of(path: &Path) -> &'static str {
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
    match ext.as_str() {
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "heic" | "svg" | "bmp" | "tiff" | "ico" => "image",
        "mp4" | "mov" | "webm" | "mkv" | "m4v" | "avi" => "video",
        "wav" | "mp3" | "m4a" | "aac" | "flac" | "ogg" | "opus" => "audio",
        "pdf" | "doc" | "docx" | "pages" | "rtf" | "key" | "ppt" | "pptx" | "xls" | "xlsx" | "numbers" | "epub" | "srt" => "doc",
        "md" | "txt" | "html" | "csv" | "json" => "text",
        "rs" | "py" | "ts" | "js" | "svelte" | "swift" | "go" | "gd" | "c" | "h" | "sh" | "css" | "tsx" | "jsx" => "code",
        _ => "file",
    }
}

pub fn expand(p: &str, home: &Path) -> PathBuf {
    match p.strip_prefix('~') {
        Some("") => home.to_path_buf(),
        Some(rest) if rest.starts_with('/') => home.join(&rest[1..]),
        _ => PathBuf::from(p),
    }
}

pub fn real_links(mut seen: Vec<String>, home: &Path) -> Vec<String> {
    seen.retain(|l| l.contains("://") || expand(l, home).exists());
    seen
}

pub struct Recent<T> {
    at: Option<std::time::Instant>,
    value: Option<T>,
}

impl<T> Default for Recent<T> {
    fn default() -> Self {
        Recent { at: None, value: None }
    }
}

impl<T> Recent<T> {
    pub fn get(&mut self, now: std::time::Instant, ttl: std::time::Duration, make: impl FnOnce() -> T) -> &T {
        if self.at.is_none_or(|at| now.duration_since(at) >= ttl) {
            self.value = Some(make());
            self.at = Some(now);
        }
        self.value.as_ref().unwrap()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Proc {
    pub pid: u32,
    pub ppid: u32,
    pub tpgid: u32,
    pub secs: u64,
    pub cmd: String,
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

fn etime_secs(s: &str) -> Option<u64> {
    let (days, rest) = s.split_once('-').map_or(Ok((0, s)), |(d, r)| d.parse::<u64>().map(|d| (d, r))).ok()?;
    let mut secs = 0;
    for part in rest.split(':') {
        secs = secs * 60 + part.parse::<u64>().ok()?;
    }
    Some(days * 86400 + secs)
}

pub fn parse_ps(text: &str) -> Vec<Proc> {
    text.lines()
        .filter_map(|l| {
            let mut it = l.split_whitespace();
            let (pid, ppid, tpgid, secs) = (it.next()?.parse().ok()?, it.next()?.parse().ok()?, it.next()?.parse::<i64>().ok()?.max(0) as u32, etime_secs(it.next()?)?);
            let cmd = it.collect::<Vec<_>>().join(" ");
            (!cmd.is_empty()).then_some(Proc { pid, ppid, tpgid, secs, cmd })
        })
        .collect()
}

pub fn lsof_records(text: &str) -> Vec<(u32, Vec<(char, &str)>)> {
    let mut out: Vec<(u32, Vec<(char, &str)>)> = Vec::new();
    for l in text.lines() {
        let Some(tag) = l.chars().next() else { continue };
        let v = &l[1..];
        if tag == 'p' {
            if let Ok(pid) = v.parse() {
                out.push((pid, Vec::new()));
            }
        } else if let Some(last) = out.last_mut() {
            last.1.push((tag, v));
        }
    }
    out
}

pub fn parse_lsof_files(text: &str) -> HashMap<u32, String> {
    lsof_records(text)
        .into_iter()
        .filter_map(|(pid, f)| {
            let reg = f.iter().any(|&(t, v)| t == 't' && v == "REG");
            let name = f.iter().find(|&&(t, _)| t == 'n').map(|&(_, v)| v.to_string());
            if reg { name.map(|n| (pid, n)) } else { None }
        })
        .collect()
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

pub fn masked(cmd: &str) -> String {
    let secret = |w: &str| ["key", "token", "secret", "password", "passwd", "auth"].iter().any(|s| w.to_lowercase().contains(s));
    let mut hide = false;
    let words = cmd.split_whitespace().map(|w| {
        if std::mem::take(&mut hide) {
            return "***".to_string();
        }
        if let Some((k, _)) = w.split_once('=').filter(|(k, _)| secret(k)) {
            return format!("{k}=***");
        }
        if w.starts_with('-') && secret(w) {
            hide = true;
        }
        match (w.find("://"), w.find('@')) {
            (Some(s), Some(at)) if at > s && w[s + 3..at].contains(':') => format!("{}***{}", &w[..s + 3], &w[at..]),
            _ => w.to_string(),
        }
    });
    words.collect::<Vec<_>>().join(" ")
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

pub fn name_of(p: &str) -> String {
    Path::new(p).file_name().and_then(|n| n.to_str()).unwrap_or(p).to_string()
}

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

pub fn find_bin(name: &str, dirs: &[PathBuf]) -> Option<PathBuf> {
    let names = crate::os::exe_names(name);
    dirs.iter().flat_map(|d| names.iter().map(move |n| d.join(n))).find(|p| crate::os::runnable(p))
}

pub fn short_error(h: &str, stderr: &str) -> String {
    match stderr.lines().map(str::trim).find(|l| !l.is_empty()) {
        Some(l) => format!("{h} could not start: {l}").chars().take(200).collect(),
        None => format!("{h} could not start"),
    }
}

pub fn move_old_data(old: &Path, new: &Path) -> bool {
    if new.exists() || !old.is_dir() {
        return false;
    }
    new.parent().is_some_and(|p| std::fs::create_dir_all(p).is_ok()) && std::fs::rename(old, new).is_ok()
}

const UNKNOWN: char = '\u{0}';

// ponytail: reads the typed line, so history recall and tab completion make it unknown; OSC 133 shell integration later.
pub fn feed_input(line: &mut String, data: &str) -> Option<String> {
    let mut done = None;
    let mut chars = data.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\r' | '\n' => {
                let l = std::mem::take(line);
                done = (!l.starts_with(UNKNOWN) && !l.trim().is_empty()).then(|| l.trim().to_string());
            }
            '\x7f' | '\x08' => {
                line.pop();
            }
            '\x03' | '\x15' => line.clear(),
            '\t' | '\x01' | '\x02' | '\x05' | '\x06' | '\x17' => line.insert(0, UNKNOWN),
            '\x1b' => {
                let mut seq = String::new();
                if chars.peek() == Some(&'[') {
                    chars.next();
                    while let Some(&n) = chars.peek() {
                        chars.next();
                        seq.push(n);
                        if n.is_ascii_alphabetic() || n == '~' {
                            break;
                        }
                    }
                }
                if seq != "200~" && seq != "201~" && !line.starts_with(UNKNOWN) {
                    line.insert(0, UNKNOWN);
                }
            }
            c if !c.is_control() => line.push(c),
            _ => {}
        }
    }
    done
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

const FILLER: &[&str] = &[
    "the", "and", "about", "find", "recently", "had", "convo", "conversation", "making", "made", "that", "was", "where",
    "what", "did", "for", "with", "this", "those", "some", "talked", "worked", "remember", "something", "show",
];

fn stem(w: &str) -> &str {
    for s in ["ing", "ers", "er", "es", "ed", "s"] {
        if let Some(r) = w.strip_suffix(s) {
            if r.len() >= 3 {
                return r;
            }
        }
    }
    w
}

fn words(s: &str) -> Vec<String> {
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

pub fn live_line(log_tail: &str, lsof: &str, home: &str, is_dir: impl Fn(&str) -> bool) -> String {
    if let Some(l) = log_tail.lines().rev().map(str::trim).find(|l| !l.is_empty()) {
        return l.chars().take(160).collect();
    }
    lsof.lines().filter_map(|l| l.strip_prefix('n')).filter(|p| (p.starts_with('/') || p.get(1..3) == Some(":/")) && !p.starts_with("/dev") && is_dir(p)).last()
        .map(|p| format!("in {}", if p == home { "~".into() } else { p.strip_prefix(&format!("{home}/")).map_or(p.to_string(), |r| format!("~/{r}")) }))
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn a_running_job_shows_its_last_line_or_the_folder_it_is_in() {
        let dir = |p: &str| p.starts_with("/u/Library") || p == "/u";
        assert_eq!(live_line("cloning…\n42%\n\n", "", "/u", dir), "42%");
        assert_eq!(live_line("", "p12\nn/u\nn/dev/null\nn/u/Library/Caches/x.db\nn/u/Library/Caches", "/u", dir), "in ~/Library/Caches");
        assert_eq!(live_line("", "p12\nn/dev/null", "/u", dir), "");
        assert_eq!(live_line("", "n/u2", "/u", |_| true), "in /u2");
        assert_eq!(live_line("", "nC:/Users/me/proj", "C:/Users/me", |_| true), "in ~/proj");
        assert_eq!(live_line(&"y".repeat(500), "", "/u", dir).chars().count(), 160);
    }

    fn dir_with(name: &str, files: &[(&str, &str)]) -> PathBuf {
        let d = std::env::temp_dir().join(format!("rume-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        for (f, body) in files {
            fs::write(d.join(f), body).unwrap();
        }
        d
    }

    #[test]
    fn describe_prefers_package_description() {
        let d = dir_with("desc-pkg", &[("package.json", r#"{"description":"A tiny notes app."}"#), ("README.md", "Something else entirely.")]);
        assert_eq!(describe(&d), "a tiny notes app");
    }

    #[test]
    fn describe_reads_cargo_and_pyproject() {
        let c = dir_with("desc-cargo", &[("Cargo.toml", "[package]\nname = \"beta-tool\"\ndescription = \"fast log viewer\"\n")]);
        assert_eq!(describe(&c), "fast log viewer");
        let p = dir_with("desc-py", &[("pyproject.toml", "[project]\nname = \"gamma\"\ndescription = \"fast log viewer\"\n")]);
        assert_eq!(describe(&p), "fast log viewer");
    }

    #[test]
    fn describe_skips_readme_headings_badges_and_html() {
        let d = dir_with("desc-readme", &[("README.md", "# alpha\n[![ci](x)](y)\n<p align=center>\n\nA budget tracker for teams. It syncs.")]);
        assert_eq!(describe(&d), "a budget tracker for teams");
    }

    #[test]
    fn git_brief_reads_branch_dirty_and_ahead() {
        assert_eq!(git_brief("## feat/x...origin/feat/x [ahead 2]\n M a.rs\n?? b.rs\n"), Some(("feat/x".into(), 2, 2)));
        assert_eq!(git_brief("## main\n"), Some(("main".into(), 0, 0)));
        assert_eq!(git_brief(""), None);
    }

    #[test]
    fn fact_line_joins_what_is_known() {
        let now = 10 * 3_600_000;
        assert_eq!(fact_line(Some(("feat/x".into(), 3, 0)), Some(("bun dev", now - 2 * 3_600_000)), now), "3 uncommitted · ran bun dev 2h ago · feat/x");
        assert_eq!(fact_line(Some(("main".into(), 0, 1)), None, now), "clean · 1 unpushed · main");
        assert_eq!(fact_line(None, Some(("ls", now - 30_000)), now), "ran ls just now");
        assert_eq!(fact_line(None, None, now), "");
    }

    #[test]
    fn peek_text_shows_head_and_refuses_binary() {
        assert_eq!(peek_text(b"a\nb\nc\n", 2), Some("a\nb".into()));
        assert_eq!(peek_text(b"PNG\0\x01", 40), None);
    }

    fn has_all(css: &str, want: &[&str]) {
        for w in want {
            assert!(css.contains(w), "missing {w} in\n{css}");
        }
    }

    #[test]
    fn theme_from_iterm() {
        let c = |name: &str, r: &str, g: &str, b: &str| format!("<key>{name}</key>\n<dict>\n<key>Blue Component</key><real>{b}</real>\n<key>Green Component</key><real>{g}</real>\n<key>Red Component</key><real>{r}</real>\n</dict>\n");
        let plist = format!("<?xml version=\"1.0\"?>\n<plist version=\"1.0\">\n<dict>\n{}{}{}{}</dict>\n</plist>",
            c("Ansi 2 Color", "0", "1", "0"), c("Ansi 4 Color", "0", "0", "1"), c("Background Color", "0.2", "0.2", "0.2"), c("Foreground Color", "1", "1", "1"));
        has_all(&theme_from("alpha", &plist).unwrap(), &["--bg: #333333", "--text: #ffffff", "--accent: #0000ff", "--ok: #00ff00", "color-scheme: dark"]);
    }

    #[test]
    fn theme_from_ghostty() {
        let t = "background = 1e1e2e\nforeground = cdd6f4\npalette = 2=#a6e3a1\npalette = 4=#89b4fa\nselection-background = 45475a\n";
        has_all(&theme_from("beta", t).unwrap(), &["--bg: #1e1e2e", "--text: #cdd6f4", "--accent: #89b4fa", "--ok: #a6e3a1", "--term-sel: #45475a", "color-scheme: dark"]);
    }

    #[test]
    fn theme_from_alacritty() {
        let t = "[colors.primary]\nbackground = \"#282c34\"\nforeground = \"#abb2bf\"\n[colors.normal]\ngreen = \"#98c379\"\nblue = \"#61afef\"\n[colors.bright]\ngreen = \"#ffffff\"\n";
        has_all(&theme_from("gamma", t).unwrap(), &["--bg: #282c34", "--text: #abb2bf", "--accent: #61afef", "--ok: #98c379"]);
    }

    #[test]
    fn theme_from_vscode() {
        let t = r##"{"name": "x", "colors": {"editor.background": "#ffffff", "terminal.background": "#1f1f1f", "terminal.foreground": "#ccccccff", "terminal.ansiGreen": "#0dbc79", "terminal.ansiBlue": "#2472c8", "terminal.selectionBackground": "#264f78"}}"##;
        has_all(&theme_from("delta", t).unwrap(), &["--bg: #1f1f1f", "--text: #cccccc", "--accent: #2472c8", "--ok: #0dbc79", "--term-sel: #264f78"]);
        let editor_only = r##"{"colors": {"editor.background": "#fafafa", "editor.foreground": "#111111"}}"##;
        has_all(&theme_from("epsilon", editor_only).unwrap(), &["--bg: #fafafa", "--text: #111111", "color-scheme: light"]);
    }

    #[test]
    fn theme_without_selection_still_complete() {
        let css = theme_from("zeta", "background = ffffff\nforeground = 000000\n").unwrap();
        has_all(&css, &["color-scheme: light", "--bg:", "--side:", "--line:", "--text:", "--dim:", "--soft:", "--sel:", "--accent:", "--onaccent:", "--ok:", "--shade:", "--term-sel:"]);
        assert_eq!(theme_from("x", "hello"), None);
    }

    #[test]
    fn history_follows_a_moved_folder() {
        let text = "{\"folder\":\"/u/Desktop/orbit\",\"cmd\":\"ls\"}\n{\"folder\":\"/u/Desktop/orbit-2\",\"cmd\":\"pwd\"}\nnot json\n";
        let out = relink_lines(text, "/u/Desktop/orbit", "/u/Projects/orbit");
        assert_eq!(out, "{\"cmd\":\"ls\",\"folder\":\"/u/Projects/orbit\"}\n{\"folder\":\"/u/Desktop/orbit-2\",\"cmd\":\"pwd\"}\nnot json\n");
    }

    #[test]
    fn readme_skips_code_and_underlined_titles() {
        let d = dir_with("readme-fence", &[("README.md", "```sh\nnpm install orbit\n```\nOrbit\n=====\n\nA tiny space game.\n")]);
        assert_eq!(describe(&d), "a tiny space game");
    }

    #[test]
    fn themes_with_short_hex_and_trailing_commas() {
        assert_eq!(hex("#fff"), Some([255, 255, 255]));
        assert_eq!(hex("#0a0"), Some([0, 170, 0]));
        assert!(theme_from("x", "background = #000\nforeground = #fff\n").is_some());
        let jsonc = "{\n  // dark\n  \"colors\": {\n    \"editor.background\": \"#101010\",\n    \"editor.foreground\": \"#eeeeee\",\n  },\n}";
        assert!(theme_from("x", jsonc).is_some());
    }

    #[test]
    fn each_project_names_its_own_tools() {
        let web = dir_with("tools-web", &[("package.json", r#"{"scripts":{"dev":"vite","build":"vite build","check":"svelte-check"}}"#), ("bun.lock", "")]);
        let t = project_tools(&web);
        assert_eq!(t.get("run").map(String::as_str), Some("bun run dev"));
        assert_eq!(t.get("build").map(String::as_str), Some("bun run build"));
        assert_eq!(t.get("lint").map(String::as_str), Some("bun run check"));
        assert_eq!(t.get("install").map(String::as_str), Some("bun install"));
        assert_eq!(t.get("test"), None);
        let go = dir_with("tools-go", &[("go.mod", "module x"), ("Makefile", "test:\n\tgo test -race ./...\n")]);
        let t = project_tools(&go);
        assert_eq!(t.get("run").map(String::as_str), Some("go run ."));
        assert_eq!(t.get("test").map(String::as_str), Some("go test ./..."));
        let made = dir_with("tools-make", &[("Makefile", "run:\n\t./serve\nbuild:\n\tcc x.c\n")]);
        assert_eq!(project_tools(&made).get("run").map(String::as_str), Some("make run"));
    }

    #[test]
    fn project_id_from_remote_or_manifest() {
        let g = dir_with("id-git", &[]);
        fs::create_dir_all(g.join(".git")).unwrap();
        fs::write(g.join(".git/config"), "[core]\n\tbare = false\n[remote \"origin\"]\n\turl = git@github.com:you/some-repo.git\n").unwrap();
        assert_eq!(project_id(&g).as_deref(), Some("git@github.com:you/some-repo.git"));
        assert_eq!(project_id(&dir_with("id-pkg", &[("package.json", r#"{"name":"alpha"}"#)])).as_deref(), Some("package.json:alpha"));
        assert_eq!(project_id(&dir_with("id-go", &[("go.mod", "module example.com/beta-tool\n\ngo 1.22\n")])).as_deref(), Some("go.mod:example.com/beta-tool"));
        assert_eq!(project_id(&dir_with("id-cargo", &[("Cargo.toml", "[package]\nname = \"gamma\"\n")])).as_deref(), Some("Cargo.toml:gamma"));
        assert_eq!(project_id(&dir_with("id-none", &[])), None);
    }

    #[test]
    fn moved_project_is_found_by_name_and_confirmed_by_id() {
        let home = dir_with("moved-home", &[]);
        let mk = |rel: &str, pkg: &str| {
            let p = home.join(rel);
            fs::create_dir_all(&p).unwrap();
            fs::write(p.join("package.json"), format!(r#"{{"name":"{pkg}"}}"#)).unwrap();
            p
        };
        let new = mk("Projects/games/orbit-game", "orbit");
        mk("Projects/orbit-game copy", "orbit");
        mk("node_modules/orbit-game", "orbit");
        let old = home.join("Desktop/orbit-game");
        assert_eq!(find_moved(&old, Some("package.json:orbit"), &home, &[]), Some(new.clone()));
        assert_eq!(find_moved(&old, None, &home, &[]), Some(new.clone()));
        assert_eq!(find_moved(&old, Some("package.json:other"), &home, &[]), None);
        assert_eq!(find_moved(&old, None, &home, &[new.to_string_lossy().into_owned()]), None, "already pinned elsewhere");
        assert_eq!(find_moved(Path::new("/Volumes/Gone/orbit-game"), None, &home, &[]), None, "a pin off home stays put");
        mk("Pictures/orbit-game", "orbit");
        assert_eq!(find_moved(&old, None, &home, &[]), Some(new.clone()), "media folders are never walked");
        mk("Archive/orbit-game", "orbit");
        assert_eq!(find_moved(&old, Some("package.json:orbit"), &home, &[]), None);
    }

    #[test]
    fn missing_folder_opens_its_nearest_parent() {
        let d = dir_with("nearest", &[]);
        assert_eq!(nearest_dir(&d.join("gone/deeper")), d);
        assert_eq!(nearest_dir(&d), d);
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn real_git_only_never_the_stub() {
        let has = |list: &'static [&'static str]| move |p: &Path| list.iter().any(|x| Path::new(x) == p);
        let pick = |list| pick_git(&crate::os::git_candidates(), has(list));
        assert_eq!(pick(&["/usr/bin/git"]), None);
        assert_eq!(pick(&["/usr/bin/git", "/Library/Developer/CommandLineTools/usr/bin/git"]), Some(PathBuf::from("/Library/Developer/CommandLineTools/usr/bin/git")));
        assert_eq!(pick(&["/opt/homebrew/bin/git", "/Library/Developer/CommandLineTools/usr/bin/git"]), Some(PathBuf::from("/opt/homebrew/bin/git")));
        assert_eq!(pick(&["/Applications/Xcode.app/Contents/Developer/usr/bin/git"]), Some(PathBuf::from("/Applications/Xcode.app/Contents/Developer/usr/bin/git")));
    }

    #[test]
    fn describe_is_empty_without_sources() {
        assert_eq!(describe(&dir_with("desc-none", &[])), "");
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
    fn a_shown_path_counts_as_a_link_only_when_the_file_is_there() {
        let home = tempfile::tempdir().unwrap();
        fs::write(home.path().join("page.html"), "x").unwrap();
        let real = home.path().join("page.html").to_string_lossy().into_owned();
        let seen: Vec<String> = ["http://127.0.0.1:4131/", "/assets/suja.jpg", "~/page.html", real.as_str(), "file:///tmp/a.html", "~/gone.png"].map(String::from).into();
        assert_eq!(real_links(seen, home.path()), ["http://127.0.0.1:4131/", "~/page.html", real.as_str(), "file:///tmp/a.html"]);
    }

    #[test]
    fn a_tilde_path_expands_to_home_and_others_stay() {
        let home = Path::new("/home/me");
        assert_eq!(expand("~/beta/a.png", home), PathBuf::from("/home/me/beta/a.png"));
        assert_eq!(expand("~", home), PathBuf::from("/home/me"));
        assert_eq!(expand("/p/a.png", home), PathBuf::from("/p/a.png"));
        assert_eq!(expand("~other/a", home), PathBuf::from("~other/a"));
    }

    #[test]
    fn a_recent_value_is_reused_until_it_goes_stale() {
        let t0 = std::time::Instant::now();
        let ms = |n| t0 + std::time::Duration::from_millis(n);
        let mut made = 0;
        let mut cache = Recent::default();
        let mut get = |at| *cache.get(at, std::time::Duration::from_millis(1000), || { made += 1; made });
        assert_eq!(get(ms(0)), 1);
        assert_eq!(get(ms(400)), 1);
        assert_eq!(get(ms(999)), 1);
        assert_eq!(get(ms(1000)), 2);
        assert_eq!(get(ms(1500)), 2);
        assert_eq!(*cache.get(ms(1500), std::time::Duration::ZERO, || 9), 9, "age zero always reads fresh");
    }

    #[test]
    fn history_keeps_the_session_each_prompt_came_from() {
        let (_, prompts) = parse_history(r#"{"display":"hi there","timestamp":1,"project":"/p/a","sessionId":"abc"}"#);
        assert_eq!(prompts[0].session, "abc");
    }

    #[test]
    fn icon_prefers_app_icon_then_favicon_then_logo() {
        let d = tempfile::tempdir().unwrap();
        assert_eq!(find_icon(d.path()), None);
        fs::create_dir_all(d.path().join("static")).unwrap();
        fs::write(d.path().join("static/logo.png"), b"x").unwrap();
        assert_eq!(find_icon(d.path()), Some(d.path().join("static/logo.png")));
        fs::write(d.path().join("static/favicon.png"), b"x").unwrap();
        assert_eq!(find_icon(d.path()), Some(d.path().join("static/favicon.png")));
        fs::write(d.path().join("icon.png"), b"x").unwrap();
        assert_eq!(find_icon(d.path()), Some(d.path().join("icon.png")));
    }

    #[test]
    fn icon_found_in_xcode_asset_catalogs_and_monorepo_apps() {
        let d = tempfile::tempdir().unwrap();
        let set = d.path().join("PadApp/Assets.xcassets/AppIcon.appiconset");
        fs::create_dir_all(&set).unwrap();
        fs::write(set.join("icon_16.png"), b"x").unwrap();
        assert_eq!(find_icon(d.path()), None, "a plain folder is not searched deep");
        project(d.path());
        fs::create_dir_all(&set).unwrap();
        fs::write(set.join("icon_16.png"), b"x").unwrap();
        fs::write(set.join("icon_512.png"), b"xxxxxxxx").unwrap();
        fs::write(set.join("Contents.json"), b"{}").unwrap();
        assert_eq!(find_icon(d.path()), Some(set.join("icon_512.png")));

        let m = tempfile::tempdir().unwrap();
        fs::write(m.path().join("package.json"), b"{}").unwrap();
        fs::create_dir_all(m.path().join("apps/web/static")).unwrap();
        fs::create_dir_all(m.path().join("node_modules/x")).unwrap();
        fs::write(m.path().join("node_modules/x/icon.png"), b"x").unwrap();
        fs::write(m.path().join("apps/web/static/favicon.png"), b"x").unwrap();
        assert_eq!(find_icon(m.path()), Some(m.path().join("apps/web/static/favicon.png")));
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
        let e = replay(&[(1, format!("cd {a}")), (2, "make".into()), (2 + 3_600_000, "make".into())], Path::new("/u"), &[]);
        assert_eq!(e[0].folder, crate::os::slash(&a));
        assert_eq!(e[1].folder, "");
    }

    #[test]
    fn hints_come_from_the_project_files() {
        let d = tempfile::tempdir().unwrap();
        fs::write(d.path().join("package.json"), r#"{"scripts":{"lint":"x","build":"x","dev":"x"}}"#).unwrap();
        fs::write(d.path().join("bun.lock"), b"").unwrap();
        project(d.path());
        assert_eq!(project_hints(d.path()), ["bun run dev", "bun run build", "bun run lint", "git status"]);
        let r = tempfile::tempdir().unwrap();
        fs::write(r.path().join("Cargo.toml"), b"").unwrap();
        fs::create_dir_all(r.path().join("src")).unwrap();
        fs::write(r.path().join("src/main.rs"), b"").unwrap();
        assert_eq!(project_hints(r.path()), ["cargo run", "cargo test"]);
        let m = tempfile::tempdir().unwrap();
        fs::write(m.path().join("Makefile"), "build:\n\tgo build\n.PHONY: test\ntest: build\n\tgo test\n").unwrap();
        fs::write(m.path().join("compose.yaml"), b"").unwrap();
        assert_eq!(project_hints(m.path()), ["make build", "make test", "docker compose up -d"]);
    }

    #[test]
    fn about_is_capped_on_a_word_boundary() {
        assert_eq!(cap_about("mac-first notes app", 32), "mac-first notes app");
        assert_eq!(cap_about("svelte starter project scaffolded with sv create and more", 32), "svelte starter project");
        assert_eq!(cap_about("  \"Paper Trail.\"\nsecond line", 32), "paper trail");
        assert_eq!(cap_about("averyveryverylongsinglewordthatneverends", 32), "");
        assert_eq!(cap_about("none\n\nThe notes only describe a template.", 32), "");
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

    #[cfg(unix)]
    #[test]
    fn programs_are_found_in_install_folders_without_rc_files() {
        let root = std::env::temp_dir().join(format!("rume-bin-{}", std::process::id()));
        let (a, b) = (root.join("a"), root.join("b"));
        fs::create_dir_all(&a).unwrap();
        fs::create_dir_all(&b).unwrap();
        fs::write(b.join("claude"), "#!/bin/sh\n").unwrap();
        fs::write(a.join("codex"), "not runnable").unwrap();
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(b.join("claude"), fs::Permissions::from_mode(0o755)).unwrap();
        assert_eq!(find_bin("claude", &[a.clone(), b.clone()]), Some(b.join("claude")));
        assert_eq!(find_bin("codex", &[a, b]), None);
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn harness_errors_shrink_to_one_line() {
        let stack = "Error: spawn /opt/x/codex ENOENT\n    at ChildProcess._handle.onexit (node:internal)\n{ errno: -2 }";
        assert_eq!(short_error("codex", stack), "codex could not start: Error: spawn /opt/x/codex ENOENT");
        assert_eq!(short_error("claude", "  \n"), "claude could not start");
        assert!(short_error("codex", &"x".repeat(500)).chars().count() <= 200);
    }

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
    fn a_command_sent_to_the_ai_for_naming_hides_secrets() {
        assert_eq!(masked("deploy --token abc123 --env prod"), "deploy --token *** --env prod");
        assert_eq!(masked("psql postgres://sam:hunter2@db/app"), "psql postgres://***@db/app");
        assert_eq!(masked("run API_KEY=sk-1 --password=hunter2 x"), "run API_KEY=*** --password=*** x");
        assert_eq!(masked("python3 serve.py --port 80"), "python3 serve.py --port 80");
    }

    #[test]
    fn ps_lines_parse_with_elapsed_time() {
        let ps = "  101     1   102     05:12 /bin/zsh -l\n  102   101   102 1-02:03:04 claude --x\n  bad line\n";
        assert_eq!(parse_ps(ps), vec![
            Proc { pid: 101, ppid: 1, tpgid: 102, secs: 312, cmd: "/bin/zsh -l".into() },
            Proc { pid: 102, ppid: 101, tpgid: 102, secs: 93784, cmd: "claude --x".into() },
        ]);
    }

    #[test]
    fn lsof_gives_file_stdout_and_listening_ports() {
        let files = "p10\nf1\ntREG\nn/tmp/t/a.output\np11\nf1\ntPIPE\nn->0x1\n";
        assert_eq!(parse_lsof_files(files), HashMap::from([(10, "/tmp/t/a.output".to_string())]));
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

    #[test]
    fn old_app_data_moves_once_and_never_overwrites() {
        let root = std::env::temp_dir().join(format!("rume-move-{}", std::process::id()));
        let (old, new) = (root.join("old"), root.join("new"));
        std::fs::create_dir_all(&old).unwrap();
        std::fs::write(old.join("saved.json"), "{}").unwrap();
        assert!(move_old_data(&old, &new));
        assert!(new.join("saved.json").exists() && !old.exists());
        std::fs::create_dir_all(&old).unwrap();
        std::fs::write(old.join("saved.json"), "stale").unwrap();
        assert!(!move_old_data(&old, &new));
        assert_eq!(std::fs::read_to_string(new.join("saved.json")).unwrap(), "{}");
        assert!(!move_old_data(&root.join("missing"), &root.join("other")));
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn answer_opens_the_folder_it_names_first() {
        let folders = ["/p/alpha.site".to_string(), "/p/beta-tool".into(), "/p/gamma".into()];
        let said = "Most likely the gamma folder, where X was done. The other candidate is beta-tool.";
        assert_eq!(named_folder(said, &folders), Some("/p/gamma".into()));
        assert_eq!(named_folder("Nothing fits that.", &folders), None);
        assert_eq!(named_folder("It is in Beta-Tool.", &folders), Some("/p/beta-tool".into()));
    }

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
    fn same_command_in_same_folder_shares_one_key() {
        assert_eq!(run_key("/p/app", "npm  run   dev "), run_key("/p/app", "npm run dev"));
        assert_eq!(run_key("/p/app/", "git push"), run_key("/p/app", "git push"));
        assert_ne!(run_key("/p/app", "npm run dev"), run_key("/p/web", "npm run dev"));
        assert_ne!(run_key("/p/app", "npm run dev"), run_key("/p/app", "npm run build"));
    }

    #[test]
    fn harness_replies_become_one_bare_command() {
        assert_eq!(bare_command("git push"), "git push");
        assert_eq!(bare_command("```zsh\n$ git push origin main\n```"), "git push origin main");
        assert_eq!(bare_command("```\ncd app &&\nnpm i\n```\n"), "cd app &&\nnpm i");
        assert_eq!(bare_command("  open -a 'Some App'  "), "open -a 'Some App'");
    }

    #[test]
    fn repo_urls_name_their_folder() {
        assert_eq!(repo_in("clone a folder for https://github.com/someone/some-repo please"), Some(("https://github.com/someone/some-repo".into(), "some-repo".into())));
        assert_eq!(repo_in("git@github.com:a/b.git"), Some(("git@github.com:a/b.git".into(), "b".into())));
        assert_eq!(repo_in("https://gitlab.com/g/sub/proj.git/"), Some(("https://gitlab.com/g/sub/proj.git".into(), "proj".into())));
        assert_eq!(repo_in("make me a todo app"), None);
        assert_eq!(repo_in("see https://example.com/docs"), None);
    }

    #[test]
    fn project_files_rank_by_name_then_recency() {
        let files: Vec<(String, u64)> = [("docs/readme-setup.md", 10), ("README.md", 5), ("src/readme_parser.rs", 50), ("src/app.ts", 99), ("vendor/readme/old.txt", 1)]
            .iter().map(|(p, t)| (p.to_string(), *t)).collect();
        assert_eq!(rank_files(&files, "readme", 10), ["README.md", "src/readme_parser.rs", "docs/readme-setup.md", "vendor/readme/old.txt"]);
        assert_eq!(rank_files(&files, "README", 1), ["README.md"]);
        assert_eq!(rank_files(&files, "src app", 10), ["src/app.ts"]);
        assert!(rank_files(&files, "nothing", 10).is_empty());
        assert!(rank_files(&files, " ", 10).is_empty());
    }

    #[test]
    fn printed_paths_come_out_of_terminal_text() {
        let out = "\x1b[34m/private/tmp/s/tiny.png\x1b[0m\r\nsaved to `~/Desktop/cut.webp`. and (/a/b/notes.md), not /usr/bin or 3/4";
        assert_eq!(printed_paths(out), ["/private/tmp/s/tiny.png", "~/Desktop/cut.webp", "/a/b/notes.md"].map(crate::os::slash));
    }

    #[test]
    fn shared_parents_of_recent_projects_are_root_candidates() {
        let recent = ["/u/code/a", "/u/work/x", "/u/code/b", "/u/code/c", "/u/work/y", "/u/notes"];
        assert_eq!(shared_parents(&recent), ["/u/code", "/u/work"].map(crate::os::slash));
        assert!(shared_parents(&["/u/one/a", "/u/two/b"]).is_empty());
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


    #[test]
    fn claude_keeps_sessions_under_the_dashed_path() {
        assert_eq!(path_slug("/Users/a/Projects/some.site"), "-Users-a-Projects-some-site");
    }

    #[test]
    fn category_comes_from_what_the_project_is() {
        let make = |files: &[(&str, &str)]| {
            let d = tempfile::tempdir().unwrap();
            for (f, body) in files {
                fs::create_dir_all(d.path().join(f).parent().unwrap()).unwrap();
                fs::write(d.path().join(f), body).unwrap();
            }
            d
        };
        let cases: &[(&[(&str, &str)], &str)] = &[
            (&[("manifest.json", r#"{"manifest_version":3}"#)], "extension"),
            (&[("project.godot", "")], "game"),
            (&[("Package.swift", "")], "apple"),
            (&[("package.json", r#"{"dependencies":{"@sveltejs/kit":"2"}}"#)], "web"),
            (&[("package.json", r#"{"bin":{"x":"x.js"}}"#)], "cli"),
            (&[("package.json", r#"{"name":"lib"}"#)], "package"),
            (&[("Cargo.toml", "[package]"), ("src/main.rs", "")], "cli"),
            (&[("Cargo.toml", "[package]"), ("src/lib.rs", "")], "package"),
            (&[("pyproject.toml", ""), ("main.py", "import fastapi")], "server"),
            (&[("go.mod", "")], "server"),
            (&[("skills/a/SKILL.md", ""), ("README.md", "")], "notes"),
            (&[("README.md", ""), ("notes.md", "")], "notes"),
            (&[("x.bin", "")], "folder"),
        ];
        for (files, want) in cases {
            assert_eq!(category(make(files).path()), *want, "{files:?}");
        }
    }

    #[test]
    #[ignore]
    fn audit_real_suggestions() {
        let home = dirs::home_dir().unwrap();
        let (recent, prompts) = parse_history(&fs::read_to_string(home.join(".claude/history.jsonl")).unwrap_or_default());
        let cmds = parse_shell_history(&String::from_utf8_lossy(&fs::read(home.join(".zsh_history")).unwrap_or_default()));
        let cmds: Vec<(u64, String)> = cmds.into_iter().enumerate().map(|(i, (_, c))| (1_000_000 + i as u64 * 60_000, c)).collect();
        let mut known: Vec<PathBuf> = prompts.iter().map(|p| PathBuf::from(&p.folder)).collect();
        known.sort();
        known.dedup();
        let events = replay(&cmds, &home, &known);
        let now = 1_000_000 + cmds.len() as u64 * 60_000;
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

    fn project(at: &Path) {
        fs::create_dir_all(at.join(".git")).unwrap();
    }

    #[test]
    fn first_folders_are_the_latest_projects_from_shell_history() {
        let d = tempfile::tempdir().unwrap();
        let h = d.path();
        let (a, b, c, loose) = (h.join("Desktop/a"), h.join("Desktop/b"), h.join("Downloads/c-main"), h.join("Desktop/loose"));
        for p in [&a, &b, &c] { project(p); }
        fs::create_dir_all(&loose).unwrap();
        let ev = |at: u64, f: &Path| Event { at, folder: f.to_string_lossy().into(), cmd: Some("ls".into()) };
        let events = vec![ev(1, &a), ev(5, &b), ev(9, &loose), ev(7, &h.join("Desktop")), ev(3, &c), ev(8, h), ev(6, &a)];
        let s = |p: &Path| p.to_string_lossy().into_owned();
        assert_eq!(first_folders(&events, &[], h, 3), vec![s(&a), s(&b), s(&c)]);
        assert_eq!(first_folders(&events, &[], h, 1), vec![s(&a)]);
        assert!(first_folders(&[], &[], h, 3).is_empty());
    }

    #[test]
    fn first_folders_come_from_agent_chats_when_the_shell_history_has_no_cd() {
        let d = tempfile::tempdir().unwrap();
        let h = d.path();
        let (a, b) = (h.join("code/a"), h.join("Downloads/b"));
        for p in [&a, &b] { project(p); }
        let s = |p: &Path| p.to_string_lossy().into_owned();
        let chats = vec![(s(&a), 2), (s(&b), 9), (s(h), 5)];
        assert_eq!(first_folders(&[], &chats, h, 3), vec![s(&b), s(&a)]);
    }

    #[test]
    fn root_is_a_folder_of_projects_that_is_not_one_itself() {
        let d = tempfile::tempdir().unwrap();
        let home = Path::new("/nowhere");
        for n in ["a", "b"] {
            project(&d.path().join(n));
        }
        assert!(!is_root(d.path(), home));
        project(&d.path().join("c"));
        assert!(is_root(d.path(), home));
        fs::write(d.path().join("package.json"), b"{}").unwrap();
        assert!(!is_root(d.path(), home));
        assert!(is_root(home, home));
    }

    #[test]
    fn projects_come_from_every_root_and_known_folders_once() {
        let d = tempfile::tempdir().unwrap();
        let (a, b) = (d.path().join("work"), d.path().join("Documents/GitHub"));
        for p in ["one", "two", "three"] { project(&a.join(p)); }
        project(&b.join("four"));
        fs::create_dir_all(a.join("notes")).unwrap();
        let x = d.path().join("Downloads");
        fs::create_dir_all(&x).unwrap();
        let known = [a.join("one"), x.clone(), d.path().join("gone")].map(|p| p.to_string_lossy().into_owned());
        let mut names: Vec<String> = all_projects(&[a.as_path(), b.as_path()], &known).into_iter().map(|c| c.name).collect();
        names.sort();
        assert_eq!(names, ["Downloads", "four", "one", "three", "two"]);
    }

    #[test]
    fn usual_project_folders_are_found_wherever_people_keep_them() {
        let d = tempfile::tempdir().unwrap();
        for p in ["a", "b", "c"] { project(&d.path().join("code").join(p)); project(&d.path().join("Documents/GitHub").join(p)); }
        project(&d.path().join("Developer/solo"));
        let found = common_roots(d.path());
        let rel: Vec<String> = found.iter().map(|p| p.strip_prefix(d.path()).unwrap().to_string_lossy().into_owned()).collect();
        assert_eq!(rel, ["code", "Documents/GitHub"]);
    }

    fn ev(at: u64, folder: &str, cmd: Option<&str>) -> Event {
        Event { at, folder: folder.into(), cmd: cmd.map(String::from) }
    }

    const DAY: u64 = 86_400_000;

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

    #[test]
    fn ignores_build_and_hidden_paths() {
        for p in ["node_modules/a.js", ".git/HEAD", "src-tauri/target/x", ".svelte-kit/o.js", "a/__pycache__/b.pyc", ".DS_Store", "x.swp"] {
            assert!(is_ignored(Path::new(p)), "{p}");
        }
        for p in ["out/frame.png", "src/main.rs", "report.pdf"] {
            assert!(!is_ignored(Path::new(p)), "{p}");
        }
    }

    #[test]
    fn kinds() {
        assert_eq!(kind_of(Path::new("a.WEBP")), "image");
        assert_eq!(kind_of(Path::new("a.mp4")), "video");
        assert_eq!(kind_of(Path::new("a.wav")), "audio");
        assert_eq!(kind_of(Path::new("a.pdf")), "doc");
        assert_eq!(kind_of(Path::new("a.rs")), "code");
        assert_eq!(kind_of(Path::new("Makefile")), "file");
    }

    #[test]
    fn feed_input_returns_line_on_enter_and_handles_backspace() {
        let mut l = String::new();
        assert_eq!(feed_input(&mut l, "pyth"), None);
        assert_eq!(feed_input(&mut l, "x\x7fon run.py"), None);
        assert_eq!(feed_input(&mut l, "\r"), Some("python run.py".into()));
        assert_eq!(l, "");
        assert_eq!(feed_input(&mut l, "\x1b[A\r"), None);
        assert_eq!(feed_input(&mut l, "ls\x03"), None);
        assert_eq!(feed_input(&mut l, "pwd\r"), Some("pwd".into()));
        for jump in ["\x01", "\x05", "\x1bb", "\x1b\x7f", "\x17"] {
            assert_eq!(feed_input(&mut l, &format!("ls{jump}x\r")), None, "{jump:?}");
        }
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
