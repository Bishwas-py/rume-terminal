use crate::os::{machine, no_git, open, open_app, plain, port_kill, port_who, quit_app, quoted, sh_arg, zip};
use serde::Serialize;
use std::collections::{HashMap, HashSet};

pub struct Matcher {
    ids: Vec<String>,
    asks: Vec<bool>,
    says: Vec<String>,
    needs: Vec<String>,
    docs: Vec<(usize, HashMap<String, f64>)>,
    idf: HashMap<String, f64>,
    vocab: HashSet<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Ranked {
    pub id: String,
    pub score: f64,
    pub asks: bool,
    pub say: String,
}

const SURE: f64 = 0.55;
const AHEAD: f64 = 0.06;

const FILLER: &[&str] = &[
    "a", "an", "the", "can", "could", "would", "will", "you", "u", "ya", "please", "pls", "plz", "me", "i", "im", "my", "mine", "to", "for",
    "this", "that", "it", "its", "fucking", "fuckin", "fuck", "damn", "bloody", "just", "now", "hey", "yo", "bro", "man", "dude", "want", "wanna",
    "need", "lets", "let", "us", "gonna", "ok", "okay", "and", "of", "on", "in", "with", "some", "stuff", "thing", "things", "real", "quick",
    "quickly", "do", "go", "be", "is", "am", "are", "for", "so", "then", "kindly", "already", "again", "also", "here", "there", "all", "up", "ur",
];

const SAME: &[(&str, &str)] = &[
    ("ship", "push"), ("upload", "push"), ("publish", "push"), ("whats", "what"), ("what's", "what"), ("changed", "change"), ("changes", "change"),
    ("modified", "change"), ("edits", "change"), ("edited", "change"), ("deps", "dependencies"), ("packages", "dependencies"), ("vscode", "editor"),
    ("cursor", "editor"), ("zed", "editor"), ("sublime", "editor"), ("chrome", "browser"), ("safari", "browser"), ("firefox", "browser"),
    ("arc", "browser"), ("brave", "browser"), ("edge", "browser"), ("localhost", "local"), ("dir", "folder"), ("directory", "folder"),
    ("repository", "repo"), ("pr", "pull_request"), ("tests", "test"), ("testing", "test"), ("compile", "build"), ("launch", "open"),
    ("stuck", "kill"), ("busy", "who"), ("using", "who"), ("uses", "who"), ("delete", "remove"), ("latest", "newest"), ("commits", "commit"),
    ("branches", "branch"), ("files", "file"), ("stashed", "stash"), ("ram", "memory"), ("cpu", "memory"), ("google", "search"),
];

fn slots(text: &str) -> String {
    text.split_whitespace().map(|w| {
        let t = w.trim_matches(|c: char| ",.;!?\"'()".contains(c));
        if t.starts_with("http://") || t.starts_with("https://") || t.starts_with("github.com/") || (t.contains('.') && t.contains('/') && !t.starts_with('.')) {
            "zurl".to_string()
        } else if t.len() >= 2 && t.len() <= 5 && t.chars().all(|c| c.is_ascii_digit()) {
            "znum".to_string()
        } else {
            w.to_string()
        }
    }).collect::<Vec<_>>().join(" ")
}

fn words(text: &str) -> Vec<String> {
    slots(&text.to_lowercase())
        .split(|c: char| !(c.is_alphanumeric() || c == '_' || c == '\''))
        .map(|w| w.trim_matches('\''))
        .filter(|w| !w.is_empty() && !FILLER.contains(w))
        .map(|w| SAME.iter().find(|(a, _)| *a == w).map(|(_, b)| b.to_string()).unwrap_or_else(|| w.to_string()))
        .collect()
}

fn close(a: &str, b: &str) -> bool {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    if a.len().abs_diff(b.len()) > 1 || a.len() < 4 {
        return false;
    }
    let mut d = vec![vec![0usize; b.len() + 1]; a.len() + 1];
    for (i, row) in d.iter_mut().enumerate() {
        row[0] = i;
    }
    for (j, cell) in d[0].iter_mut().enumerate() {
        *cell = j;
    }
    for i in 1..=a.len() {
        for j in 1..=b.len() {
            let cost = usize::from(a[i - 1] != b[j - 1]);
            d[i][j] = (d[i - 1][j] + 1).min(d[i][j - 1] + 1).min(d[i - 1][j - 1] + cost);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                d[i][j] = d[i][j].min(d[i - 2][j - 2] + 1);
            }
        }
    }
    d[a.len()][b.len()] <= 1
}

fn features(ws: &[String]) -> HashMap<String, f64> {
    let mut f = HashMap::new();
    for w in ws {
        *f.entry(format!("w:{w}")).or_insert(0.0) += 1.0;
        let padded: Vec<char> = format!("^{w}$").chars().collect();
        for g in padded.windows(3) {
            *f.entry(format!("g:{}", g.iter().collect::<String>())).or_insert(0.0) += 0.25;
        }
    }
    for pair in ws.windows(2) {
        *f.entry(format!("b:{} {}", pair[0], pair[1])).or_insert(0.0) += 0.5;
    }
    f
}

fn weigh(f: HashMap<String, f64>, idf: &HashMap<String, f64>) -> HashMap<String, f64> {
    let mut v: HashMap<String, f64> = f.into_iter().filter_map(|(k, x)| idf.get(&k).map(|w| (k, x * w))).collect();
    let n = v.values().map(|x| x * x).sum::<f64>().sqrt();
    if n > 0.0 {
        v.values_mut().for_each(|x| *x /= n);
    }
    v
}

impl Matcher {
    pub fn with(taught: &[(String, String)]) -> Matcher {
        let mut all: Vec<serde_json::Value> = serde_json::from_str(include_str!("../intents.json")).unwrap_or_default();
        for (text, id) in taught {
            if let Some(ex) = all.iter_mut().find(|i| i["id"] == id.as_str()).and_then(|i| i["examples"].as_array_mut()) {
                ex.push(text.as_str().into());
            }
        }
        Matcher::from_json(&serde_json::Value::from(all).to_string())
    }

    pub fn from_json(json: &str) -> Matcher {
        #[derive(serde::Deserialize)]
        struct Raw {
            id: String,
            #[serde(default)]
            asks: bool,
            #[serde(default)]
            needs: String,
            say: Option<String>,
            examples: Vec<String>,
        }
        let raw: Vec<Raw> = serde_json::from_str(json).unwrap_or_default();
        let raw_docs: Vec<(usize, Vec<String>)> = raw.iter().enumerate().flat_map(|(i, r)| r.examples.iter().map(move |e| (i, words(e)))).collect();
        let vocab: HashSet<String> = raw_docs.iter().flat_map(|(_, ws)| ws.iter().cloned()).collect();
        let feats: Vec<(usize, HashMap<String, f64>)> = raw_docs.into_iter().map(|(i, ws)| (i, features(&ws))).collect();
        let mut df: HashMap<String, f64> = HashMap::new();
        for (_, f) in &feats {
            for k in f.keys() {
                *df.entry(k.clone()).or_insert(0.0) += 1.0;
            }
        }
        let n = feats.len() as f64;
        let idf: HashMap<String, f64> = df.into_iter().map(|(k, d)| (k, (1.0 + n / d).ln())).collect();
        let docs = feats.into_iter().map(|(i, f)| (i, weigh(f, &idf))).collect();
        Matcher { ids: raw.iter().map(|r| r.id.clone()).collect(), asks: raw.iter().map(|r| r.asks).collect(),
            says: raw.iter().map(|r| r.say.as_ref().or(r.examples.iter().find(|e| e.split_whitespace().count() >= 3)).or(r.examples.first()).cloned().unwrap_or_default()).collect(),
            needs: raw.iter().map(|r| r.needs.clone()).collect(), docs, idf, vocab }
    }

    fn fix(&self, w: String) -> String {
        if self.vocab.contains(&w) {
            return w;
        }
        let near: Vec<&String> = self.vocab.iter().filter(|v| close(&w, v)).collect();
        if near.len() == 1 { near[0].clone() } else { w }
    }

    pub fn rank(&self, text: &str) -> Vec<Ranked> {
        let ws: Vec<String> = words(text).into_iter().map(|w| self.fix(w)).collect();
        let known = ws.iter().filter(|w| self.vocab.contains(*w)).count() as f64 / ws.len().max(1) as f64;
        let q = weigh(features(&ws), &self.idf);
        let mut best = vec![0.0f64; self.ids.len()];
        for (i, d) in &self.docs {
            let s: f64 = q.iter().filter_map(|(k, x)| d.get(k).map(|y| x * y)).sum();
            best[*i] = best[*i].max(s * (0.2 + 0.8 * known));
        }
        for (i, need) in self.needs.iter().enumerate() {
            if !need.is_empty() && !ws.contains(need) {
                best[i] *= 0.5;
            }
        }
        let mut out: Vec<Ranked> = best.into_iter().enumerate().map(|(i, score)| Ranked { id: self.ids[i].clone(), score, asks: self.asks[i], say: self.says[i].clone() }).collect();
        out.sort_by(|a, b| b.score.total_cmp(&a.score));
        out
    }

    pub fn phrases(&self) -> Vec<(String, String)> {
        let mut seen = HashSet::new();
        self.ids.iter().zip(&self.says).filter(|(id, s)| !s.is_empty() && seen.insert(id.as_str())).map(|(id, s)| (id.clone(), s.clone())).collect()
    }

    pub fn pick(&self, text: &str) -> Result<Ranked, Vec<Ranked>> {
        let ranked = self.rank(text);
        let (top, next) = (ranked.first().map_or(0.0, |r| r.score), ranked.get(1).map_or(0.0, |r| r.score));
        let ws: Vec<String> = words(text).into_iter().map(|w| self.fix(w)).collect();
        let bare_verb = ws.len() == 1 && !self.docs.iter().any(|(_, d)| d.contains_key(&format!("w:{}", ws[0])) && d.keys().filter(|k| k.starts_with("w:")).count() == 1);
        if top >= SURE && top - next >= AHEAD && !bare_verb {
            return Ok(ranked[0].clone());
        }
        Err(ranked.into_iter().take(3).filter(|r| r.score > 0.2).collect())
    }
}

const UNSURE: &str = "not sure how to do that";

#[derive(Default, Clone, Copy)]
pub struct Needs {
    pub git: bool,
    pub ports: bool,
    pub apps: bool,
    pub tools: bool,
}

pub fn needs(id: &str) -> Needs {
    Needs {
        git: id.starts_with("git."),
        ports: id == "web.local",
        apps: matches!(id, "sys.app_open" | "sys.app_quit" | "project.editor"),
        tools: id.starts_with("project."),
    }
}

#[derive(Default)]
pub struct Here {
    pub win: bool,
    pub folder: String,
    pub git: bool,
    pub repo: bool,
    pub branch: String,
    pub upstream: bool,
    pub remote: String,
    pub dirty: Vec<String>,
    pub branches: Vec<String>,
    pub tools: HashMap<String, String>,
    pub ports: Vec<u16>,
    pub seen: Vec<String>,
    pub apps: Vec<String>,
    pub projects: Vec<String>,
}

#[derive(Debug, PartialEq, Serialize)]
#[serde(tag = "kind", content = "value", rename_all = "lowercase")]
pub enum Act {
    Run { cmd: String, risky: bool },
    Open(String),
    Move(String),
    Ask(String),
    Copy,
    Clip(String),
}

fn ask(say: impl Into<String>) -> Act {
    Act::Ask(say.into())
}

fn run(cmd: impl Into<String>) -> Act {
    Act::Run { cmd: cmd.into(), risky: false }
}

fn risky(cmd: impl Into<String>) -> Act {
    Act::Run { cmd: cmd.into(), risky: true }
}

fn tokens(text: &str) -> Vec<String> {
    text.to_lowercase().split_whitespace().map(|w| w.trim_matches(|c: char| ",;!?\"'()".contains(c)).trim_end_matches('.').to_string()).filter(|w| !w.is_empty()).collect()
}

fn ref_name(s: &str) -> bool {
    !s.is_empty() && !s.starts_with('-') && s.chars().all(|c| c.is_ascii_alphanumeric() || "._/-".contains(c))
}

fn name_after(ts: &[String], keys: &[&str]) -> Option<String> {
    ts.windows(2).find(|w| keys.contains(&w[0].as_str())).map(|w| w[1].clone())
}

fn port_in(ts: &[String]) -> Option<u16> {
    ts.iter().find(|t| t.len() >= 2 && t.len() <= 5 && t.chars().all(|c| c.is_ascii_digit())).and_then(|t| t.parse().ok())
}

fn is_local(link: &str) -> bool {
    link.starts_with('/') || link.starts_with("file://") || ["localhost", "127.0.0.1", "0.0.0.0"].iter().any(|h| link.split("://").nth(1).is_some_and(|r| r.starts_with(h)))
}

fn url_in(text: &str) -> Option<String> {
    text.split_whitespace().map(|w| w.trim_matches(|c: char| ",;!?\"'()".contains(c)).trim_end_matches('.')).find(|w| {
        w.contains("://") || (w.contains('.') && !w.starts_with('.') && w.split('.').next_back().is_some_and(|tld| tld.len() >= 2 && tld.chars().all(|c| c.is_ascii_alphabetic())))
    }).map(|w| if w.contains("://") { w.to_string() } else { format!("https://{w}") })
}

fn encode(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

const BROWSERS: &[(&str, &str)] = &[("chrome", "Google Chrome"), ("safari", "Safari"), ("firefox", "Firefox"), ("arc", "Arc"), ("brave", "Brave Browser"), ("edge", "Microsoft Edge")];
const EDITORS: &[(&str, &str)] = &[("cursor", "Cursor"), ("vscode", "Visual Studio Code"), ("code", "Visual Studio Code"), ("zed", "Zed"), ("sublime", "Sublime Text"), ("xcode", "Xcode")];
const VAGUE: &[&str] = &["google", "microsoft", "app", "the", "pro", "for", "desktop", "studio"];
const ASKED: &[&str] = &[
    "open", "launch", "start", "fire", "quit", "close", "kill", "exit", "force", "app", "find", "file", "files", "where", "is", "locate", "search",
    "look", "named", "called", "show", "in", "here", "folder", "make", "create", "new", "add", "directory", "mkdir", "the", "a", "an", "my", "me",
    "for", "please", "pls", "can", "you", "up", "this", "that",
];

fn in_text(ts: &[String], name: &str) -> bool {
    let joined = format!(" {} ", ts.join(" "));
    let n = name.to_lowercase();
    joined.contains(&format!(" {n} ")) || n.split_whitespace().filter(|w| w.len() >= 3 && !VAGUE.contains(w)).any(|w| ts.iter().any(|t| t == w))
}

fn app_in(ts: &[String], apps: &[String]) -> Option<String> {
    let joined = format!(" {} ", ts.join(" "));
    apps.iter().find(|a| joined.contains(&format!(" {} ", a.to_lowercase()))).or_else(|| apps.iter().find(|a| in_text(ts, a))).cloned()
}

fn leftover(ts: &[String]) -> Option<String> {
    ts.iter().find(|t| !ASKED.contains(&t.as_str()) && !FILLER.contains(&t.as_str())).cloned()
}

fn message(dirty: &[String]) -> String {
    let names: Vec<&str> = dirty.iter().map(|p| p.rsplit('/').next().unwrap_or(p)).collect();
    let list = match names.len() {
        1 => names[0].to_string(),
        2 | 3 => format!("{} and {}", names[..names.len() - 1].join(", "), names[names.len() - 1]),
        n => format!("{}, {} and {} more", names[0], names[1], n - 2),
    };
    format!("Update {list}")
}

fn web_of(remote: &str) -> Option<String> {
    let r = remote.trim().trim_end_matches(".git");
    let r = if let Some(rest) = r.strip_prefix("git@") { format!("https://{}", rest.replacen(':', "/", 1)) } else { r.to_string() };
    let (scheme, rest) = r.split_once("://")?;
    let rest = rest.rsplit_once('@').map_or(rest, |(_, host)| host);
    Some(format!("{}://{rest}", if scheme == "ssh" { "https" } else { scheme }))
}

fn project_named(ts: &[String], projects: &[String]) -> Option<String> {
    let words = |s: &str| s.to_lowercase().replace(['-', '_', '.'], " ");
    let norm = |p: &str| words(p.rsplit('/').next().unwrap_or(p));
    let joined = format!(" {} ", words(&ts.join(" ")));
    projects.iter().filter(|p| {
        let n = norm(p);
        joined.contains(&format!(" {n} ")) || n.split_whitespace().all(|w| joined.contains(&format!(" {w} ")))
    }).max_by_key(|p| norm(p).len()).cloned()
}

pub fn resolve(id: &str, text: &str, h: &Here) -> Act {
    let ts = tokens(text);
    if id.starts_with("git.") && id != "git.clone" {
        if !h.git {
            return ask(no_git(h.win));
        }
        if !h.repo && id != "git.init" {
            return ask("this folder isn't a git repo yet");
        }
    }
    let tool = |kind: &str, verb: &str| h.tools.get(kind).map_or_else(|| ask(format!("I don't know how to {verb} this project")), |c| run(c.clone()));
    let commit = || if h.dirty.is_empty() { None } else { Some(format!("git add -A && git commit -m {}", quoted(&message(&h.dirty)))) };
    match id {
        "git.push" => {
            let push = if h.upstream { "git push".to_string() } else { format!("git push -u origin {}", sh_arg(&h.branch)) };
            commit().map_or_else(|| run(push.clone()), |c| risky(format!("{c} && {push}")))
        }
        "git.pull" => run("git pull"),
        "git.commit" => commit().map_or_else(|| ask("nothing to commit, the folder is clean"), risky),
        "git.status" => run("git status"),
        "git.diff" => run("git diff --stat && git diff"),
        "git.log" => run("git log --oneline -15"),
        "git.branches" => run("git branch -vv"),
        "git.branch_new" => match name_after(&ts, &["called", "named", "-b"]) {
            None => ask("what should the new branch be called?"),
            Some(n) if !ref_name(&n) => ask("branch names can use letters, numbers, and - _ . /"),
            Some(n) => run(format!("git switch -c {n}")),
        },
        "git.branch_switch" => ts.iter().find(|t| h.branches.contains(t)).map_or_else(|| ask(format!("which branch? you have {}", h.branches.join(", "))), |b| run(format!("git switch {}", sh_arg(b)))),
        "git.stash" => run("git stash push -u"),
        "git.unstash" => run("git stash pop"),
        "git.undo" => risky("git reset --soft HEAD~1"),
        "git.discard" => risky("git reset --hard && git clean -fd"),
        "git.init" => run("git init"),
        "git.clone" => ask("paste the repo link along with it"),
        "git.web" => web_of(&h.remote).map_or_else(|| ask("this repo has no remote yet"), |u| run(open(h.win, &u))),
        "git.pr" => web_of(&h.remote).map_or_else(|| ask("this repo has no remote yet"), |u| run(open(h.win, &format!("{u}/compare/{}?expand=1", h.branch)))),
        "project.run" => tool("run", "run"),
        "project.build" => tool("build", "build"),
        "project.test" => tool("test", "test"),
        "project.install" => tool("install", "install"),
        "project.lint" => tool("lint", "check"),
        "project.editor" => {
            let named = EDITORS.iter().find(|(k, _)| ts.iter().any(|t| t == k)).map(|(_, a)| a.to_string());
            named.or_else(|| EDITORS.iter().map(|(_, a)| a.to_string()).find(|a| h.apps.contains(a))).map_or_else(|| ask(format!("no code editor found on this {}", machine(h.win))), |a| run(open_app(h.win, &a, Some("."))))
        }
        "project.finder" | "sys.ip" | "sys.battery" | "sys.processes" => run(plain(h.win, id)),
        "project.path" => run("pwd | tr -d '\\n' | pbcopy && pwd"),
        "project.open" => project_named(&ts, &h.projects).map_or_else(|| ask("which project? none of yours matched"), Act::Open),
        "session.move" => project_named(&ts, &h.projects).map_or_else(|| ask("move it to which project? none of yours matched"), Act::Move),
        "project.path" => if h.folder.is_empty() { ask("no session is open, so there's no path to copy") } else { Act::Clip(h.folder.clone()) },
        "project.size" => run("du -sh ."),
        "web.local" => {
            let browser = BROWSERS.iter().find(|(k, _)| ts.iter().any(|t| t == k)).map(|(_, a)| *a);
            let go = |target: String| run(match browser { Some(b) => open_app(h.win, b, Some(&target)), None => open(h.win, &target) });
            let served = ["localhost", "server", "port"].iter().any(|w| ts.iter().any(|t| t == w));
            let shown = h.seen.iter().rev().find(|l| is_local(l) && (!served || l.starts_with("http")));
            match (port_in(&ts), shown, h.ports.first()) {
                (Some(p), _, _) => go(format!("http://localhost:{p}")),
                (None, Some(l), _) => go(l.clone()),
                (None, None, Some(p)) => go(format!("http://localhost:{p}")),
                (None, None, None) => ask("nothing is serving from this folder yet, start it first"),
            }
        }
        "term.copy_block" => Act::Copy,
        "web.url" => url_in(text).or_else(|| h.seen.last().cloned()).map_or_else(|| ask("which link?"), |u| run(open(h.win, &u))),
        "web.search" => {
            let lead = ["google", "search", "look", "up", "for", "the", "web", "online", "it"];
            let q: Vec<&str> = ts.iter().map(String::as_str).skip_while(|t| lead.contains(t)).collect();
            if q.is_empty() { ask("search for what?") } else { run(open(h.win, &format!("https://www.google.com/search?q={}", encode(&q.join(" "))))) }
        }
        "sys.port_who" => run(port_who(h.win, port_in(&ts))),
        "sys.port_kill" => port_in(&ts).map_or_else(|| ask("which port?"), |p| risky(port_kill(h.win, p))),
        "sys.app_open" => app_in(&ts, &h.apps).map_or_else(|| ask(format!("no app called {} on this {}", leftover(&ts).unwrap_or_default(), machine(h.win))), |a| run(open_app(h.win, &a, None))),
        "sys.app_quit" => app_in(&ts, &h.apps).map_or_else(|| ask("which app?"), |a| risky(quit_app(h.win, &a))),
        "sys.disk" => run("df -h /"),
        "files.find" => leftover(&ts).map_or_else(|| ask("find what?"), |w| run(format!("find . -iname {} -not -path '*/node_modules/*' -not -path '*/.git/*' | head -50", quoted(&format!("*{w}*"))))),
        "files.mkdir" => name_after(&ts, &["called", "named"]).or_else(|| leftover(&ts)).map_or_else(|| ask("what should the folder be called?"), |n| run(format!("mkdir -p {}", quoted(&n)))),
        "files.zip" => {
            let name = h.folder.rsplit('/').next().filter(|n| !n.is_empty()).unwrap_or("archive");
            run(zip(h.win, &format!("../{name}.zip")))
        }
        "files.list" => run("ls -la"),
        "files.recent" => run("find . -type f -mtime -2 -not -path '*/.git/*' -not -path '*/node_modules/*' | head -30"),
        _ => ask(UNSURE),
    }
}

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
    let ai: Vec<&str> = std::iter::once("ai").chain(crate::harness::ALL.iter().map(|h| h.bin)).collect();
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

    fn matcher() -> Matcher {
        Matcher::from_json(include_str!("../intents.json"))
    }

    const IN_SCOPE: &[(&str, &str)] = &[
        ("can you push this to my fucking repo", "git.push"),
        ("push it", "git.push"),
        ("psuh my stuff", "git.push"),
        ("yo ship this to github", "git.push"),
        ("plz push the changes to origin", "git.push"),
        ("send my code up to github bro", "git.push"),
        ("commit and push everything", "git.push"),
        ("pull the latest stuff", "git.pull"),
        ("get latest from remote", "git.pull"),
        ("update this repo from github", "git.pull"),
        ("commit my work", "git.commit"),
        ("make a commit pls", "git.commit"),
        ("whats changed", "git.diff"),
        ("what did i change", "git.diff"),
        ("show me the diff", "git.diff"),
        ("do i have anything uncommitted", "git.status"),
        ("show recent commits", "git.log"),
        ("make a new branch called login-page", "git.branch_new"),
        ("create branch named fix-nav", "git.branch_new"),
        ("switch to main", "git.branch_switch"),
        ("go to the dev branch", "git.branch_switch"),
        ("which branch am i on", "git.branches"),
        ("stash my stuff", "git.stash"),
        ("bring back my stashed changes", "git.unstash"),
        ("undo the last commit", "git.undo"),
        ("throw away all my changes", "git.discard"),
        ("clone github.com/someone/some-repo", "git.clone"),
        ("clone this for me https://github.com/x/y", "git.clone"),
        ("open this repo on github", "git.web"),
        ("make a pull request", "git.pr"),
        ("turn this into a git repo", "git.init"),
        ("run this thing", "project.run"),
        ("start the dev server", "project.run"),
        ("spin up the app", "project.run"),
        ("build it", "project.build"),
        ("compile this", "project.build"),
        ("run the tests", "project.test"),
        ("are the tests passing", "project.test"),
        ("install the deps", "project.install"),
        ("install dependencies please", "project.install"),
        ("lint the code", "project.lint"),
        ("open this in vscode", "project.editor"),
        ("open in cursor", "project.editor"),
        ("show this folder in finder", "project.finder"),
        ("move this chat to actual projects beta-tool", "session.move"),
        ("continue this conversation in my notes app", "session.move"),
        ("hand this session over to orbit", "session.move"),
        ("take me to my notes project", "project.open"),
        ("open my recent game app", "project.open"),
        ("copy the path", "project.path"),
        ("how big is this folder", "project.size"),
        ("open my current local url in chrome", "web.local"),
        ("open localhost in safari", "web.local"),
        ("show the dev server in the browser", "web.local"),
        ("open preview", "web.local"),
        ("preview it", "web.local"),
        ("open https://news.ycombinator.com", "web.url"),
        ("copy the code block it just gave me", "term.copy_block"),
        ("copy the full path of this folder", "project.path"),
        ("google how to exit vim", "web.search"),
        ("what's running on port 3000", "sys.port_who"),
        ("who is using port 8080", "sys.port_who"),
        ("kill port 3000", "sys.port_kill"),
        ("port 5173 is stuck, kill it", "sys.port_kill"),
        ("open spotify", "sys.app_open"),
        ("launch slack for me", "sys.app_open"),
        ("quit slack", "sys.app_quit"),
        ("how much disk space do i have", "sys.disk"),
        ("whats my ip", "sys.ip"),
        ("how much battery is left", "sys.battery"),
        ("what is eating my cpu", "sys.processes"),
        ("find the readme file", "files.find"),
        ("create a folder called assets", "files.mkdir"),
        ("zip this folder", "files.zip"),
        ("list the files here", "files.list"),
        ("which files did i edit recently", "files.recent"),
    ];

    const OUT_OF_SCOPE: &[&str] = &[
        "convert every png here to webp",
        "write me a poem",
        "make it faster",
        "kill it",
        "say hi",
        "what is the meaning of life",
        "refactor the auth module",
        "translate this to spanish",
        "order a pizza",
        "tell me a joke",
        "explain this error",
        "rename all the files to lowercase",
        "send an email to my boss",
        "book a meeting tomorrow",
        "why is my app slow",
        "draw a cat",
    ];

    #[test]
    fn every_listed_phrase_does_its_own_thing() {
        let m = matcher();
        let says = m.phrases();
        assert!(says.len() >= 20, "only {} phrases", says.len());
        assert!(says.contains(&("web.local".into(), "open preview".into())));
        for (id, say) in says {
            assert_eq!(m.pick(&say).map(|r| r.id).ok().as_deref(), Some(id.as_str()), "{say}");
        }
    }

    #[test]
    fn messy_requests_find_their_intent() {
        let m = matcher();
        let misses: Vec<String> = IN_SCOPE.iter().filter_map(|(text, want)| match m.pick(text) {
            Ok(r) if r.id == *want => None,
            Ok(r) => Some(format!("{text:?} -> {} (want {want})", r.id)),
            Err(top) => Some(format!("{text:?} -> unsure {:?} (want {want})", top.iter().map(|r| format!("{} {:.2}", r.id, r.score)).collect::<Vec<_>>())),
        }).collect();
        let right = IN_SCOPE.len() - misses.len();
        assert!(right * 100 >= IN_SCOPE.len() * 90, "{right}/{} right\n{}", IN_SCOPE.len(), misses.join("\n"));
    }

    #[test]
    fn out_of_scope_never_runs() {
        let m = matcher();
        let ran: Vec<String> = OUT_OF_SCOPE.iter().filter_map(|t| m.pick(t).ok().map(|r| format!("{t:?} -> {} {:.2}", r.id, r.score))).collect();
        assert!(ran.is_empty(), "these would run:\n{}", ran.join("\n"));
    }

    fn repo() -> Here {
        Here { git: true, repo: true, branch: "main".into(), upstream: true, remote: "git@github.com:you/orbit.git".into(), branches: vec!["main".into(), "dev".into()], ..Here::default() }
    }

    fn cmd(a: Act) -> String {
        match a {
            Act::Run { cmd, .. } => cmd,
            other => panic!("wanted a command, got {other:?}"),
        }
    }

    #[test]
    fn push_commits_first_and_names_the_files() {
        let h = Here { dirty: vec!["src/app.rs".into(), "README.md".into()], ..repo() };
        assert_eq!(cmd(resolve("git.push", "push it", &h)), "git add -A && git commit -m \"Update app.rs and README.md\" && git push");
        let h = Here { dirty: (0..5).map(|i| format!("f{i}.ts")).collect(), upstream: false, ..repo() };
        assert_eq!(cmd(resolve("git.push", "push", &h)), "git add -A && git commit -m \"Update f0.ts, f1.ts and 3 more\" && git push -u origin main");
        assert_eq!(cmd(resolve("git.push", "push", &repo())), "git push");
    }

    #[test]
    fn names_from_the_sentence_or_the_repo_never_reach_the_shell_raw() {
        assert!(matches!(resolve("git.branch_new", "new branch called a;reboot", &repo()), Act::Ask(_)));
        let odd = Here { branch: "x$(id)".into(), upstream: false, ..repo() };
        assert_eq!(cmd(resolve("git.push", "push", &odd)), "git push -u origin 'x$(id)'");
        let h = Here { branches: vec!["main".into(), "a;b".into()], ..repo() };
        assert_eq!(cmd(resolve("git.branch_switch", "switch to a;b", &h)), "git switch 'a;b'");
        let apps = Here { apps: vec!["Bob's App".into()], ..Here::default() };
        assert_eq!(cmd(resolve("sys.app_quit", "quit bob's app", &apps)), "osascript -e 'quit app \"Bob'\\''s App\"'");
    }

    #[test]
    fn committing_on_your_behalf_waits_for_a_look() {
        let h = Here { dirty: vec!["a.rs".into()], ..repo() };
        assert!(matches!(resolve("git.push", "push", &h), Act::Run { risky: true, .. }));
        assert!(matches!(resolve("git.commit", "commit", &h), Act::Run { risky: true, .. }));
        assert!(matches!(resolve("git.push", "push", &repo()), Act::Run { risky: false, .. }));
    }

    #[test]
    fn git_asks_instead_of_failing() {
        assert_eq!(resolve("git.push", "push", &Here::default()), Act::Ask("git isn't on this Mac".into()));
        assert_eq!(resolve("git.pull", "pull", &Here { git: true, ..Here::default() }), Act::Ask("this folder isn't a git repo yet".into()));
        assert_eq!(cmd(resolve("git.init", "make this a repo", &Here { git: true, ..Here::default() })), "git init");
    }

    #[test]
    fn branches_take_their_names_from_the_sentence() {
        assert_eq!(cmd(resolve("git.branch_new", "make a new branch called login-page", &repo())), "git switch -c login-page");
        assert_eq!(cmd(resolve("git.branch_switch", "go to the dev branch", &repo())), "git switch dev");
        assert!(matches!(resolve("git.branch_switch", "switch branch", &repo()), Act::Ask(_)));
    }

    #[test]
    fn local_url_opens_in_the_named_browser() {
        let h = Here { ports: vec![5173, 8080], ..Here::default() };
        assert_eq!(cmd(resolve("web.local", "open my current local url in chrome", &h)), "open -a \"Google Chrome\" \"http://localhost:5173\"");
        assert_eq!(cmd(resolve("web.local", "open localhost", &h)), "open \"http://localhost:5173\"");
        assert!(matches!(resolve("web.local", "open localhost", &Here::default()), Act::Ask(_)));
    }

    #[test]
    fn the_newest_link_on_screen_is_what_open_means() {
        let seen = vec!["http://localhost:3000/".into(), "https://example.com/docs".into(), "file:///Users/me/work/out/a.html".into()];
        let h = Here { ports: vec![8080], seen, ..Here::default() };
        assert_eq!(cmd(resolve("web.local", "open the page", &h)), "open \"file:///Users/me/work/out/a.html\"");
        assert_eq!(cmd(resolve("web.local", "open the dev server in safari", &h)), "open -a \"Safari\" \"http://localhost:3000/\"");
        assert_eq!(cmd(resolve("web.local", "open localhost 8080", &h)), "open \"http://localhost:8080\"");
        assert_eq!(cmd(resolve("web.url", "open that link", &h)), "open \"file:///Users/me/work/out/a.html\"");
        assert_eq!(cmd(resolve("web.url", "open example.org", &h)), "open \"https://example.org\"");
    }

    fn full() -> Here {
        Here {
            folder: "/home/me/beta-tool".into(),
            git: true,
            repo: true,
            branch: "feature".into(),
            upstream: true,
            remote: "git@github.com:acme/beta-tool.git".into(),
            dirty: vec!["src/a.rs".into()],
            branches: vec!["main".into(), "feature".into()],
            tools: [("run", "bun run dev"), ("build", "bun run build"), ("test", "bun test"), ("install", "bun install"), ("lint", "bunx eslint .")]
                .iter().map(|(k, v)| (k.to_string(), v.to_string())).collect(),
            ports: vec![5173],
            seen: vec!["http://localhost:5173/".into()],
            apps: vec!["Safari".into(), "Visual Studio Code".into(), "Spotify".into()],
            projects: vec!["/home/me/beta-tool".into(), "/home/me/acme".into()],
        }
    }

    fn every_example() -> Vec<(String, String)> {
        let all: Vec<serde_json::Value> = serde_json::from_str(include_str!("../intents.json")).unwrap();
        all.iter().flat_map(|i| {
            let id = i["id"].as_str().unwrap().to_string();
            i["examples"].as_array().unwrap().iter().filter_map(|e| e.as_str()).map(move |e| (id.clone(), e.to_string())).collect::<Vec<_>>()
        }).collect()
    }

    #[test]
    fn every_command_in_the_phrase_list_has_a_way_to_resolve() {
        for (id, ex) in every_example() {
            assert_ne!(resolve(&id, &ex, &full()), Act::Ask(UNSURE.into()), "{id} has phrases but resolve doesn't know it");
        }
        assert_eq!(resolve("nothing.here", "do a thing", &full()), Act::Ask(UNSURE.into()));
    }

    #[test]
    fn every_command_resolves_the_same_with_only_the_facts_it_needs() {
        let all: Vec<serde_json::Value> = serde_json::from_str(include_str!("../intents.json")).unwrap();
        for i in &all {
            let id = i["id"].as_str().unwrap();
            let n = needs(id);
            for (ex, seen) in i["examples"].as_array().unwrap().iter().filter_map(|e| e.as_str()).flat_map(|e| [(e, true), (e, false)]) {
                let fresh = || { let mut h = full(); if !seen { h.seen.clear(); } h };
                let f = fresh();
                let mut only = fresh();
                if !n.git { (only.git, only.repo, only.branch, only.upstream, only.remote, only.dirty, only.branches) = Default::default(); }
                if !n.ports { only.ports.clear(); }
                if !n.apps { only.apps.clear(); }
                if !n.tools { only.tools.clear(); }
                assert_eq!(resolve(id, ex, &only), resolve(id, ex, &f), "{id}: {ex}");
            }
        }
    }

    #[test]
    fn the_path_is_copied_only_from_an_open_session() {
        let h = Here { folder: "/home/me/beta-tool".into(), ..Here::default() };
        assert_eq!(resolve("project.path", "copy the path", &h), Act::Clip("/home/me/beta-tool".into()));
        assert!(matches!(resolve("project.path", "copy the path", &Here::default()), Act::Ask(_)));
    }

    #[test]
    fn windows_runs_from_git_bash_and_reaches_for_powershell_only_when_needed() {
        let h = Here { win: true, ports: vec![5173], apps: vec!["Google Chrome".into(), "Acme's App".into()], folder: "C:/Users/me/kit".into(), ..Here::default() };
        assert_eq!(cmd(resolve("web.local", "open localhost", &h)), "powershell.exe -NoProfile -Command 'Start-Process '\\''http://localhost:5173'\\'''");
        let chrome = cmd(resolve("web.local", "open my current local url in chrome", &h));
        assert!(chrome.contains("-Filter '\\''Google Chrome.lnk'\\''") && chrome.contains("-ArgumentList '\\''http://localhost:5173'\\''"), "{chrome}");
        assert!(cmd(resolve("sys.app_quit", "quit acme's app", &h)).contains("CloseMainWindow"));
        assert_eq!(cmd(resolve("sys.port_who", "who uses port 8080", &h)), "netstat -ano | grep LISTENING | grep ':8080 '");
        assert!(cmd(resolve("sys.port_kill", "kill port 5173", &h)).contains("Get-NetTCPConnection -State Listen -LocalPort 5173"));
        assert!(cmd(resolve("files.zip", "zip this", &h)).contains("Compress-Archive"));
        assert_eq!(resolve("git.push", "push", &Here { win: true, ..Here::default() }), Act::Ask("git isn't on this PC".into()));
        assert_eq!(cmd(resolve("files.list", "list files", &h)), "ls -la");
        let seen = Here { win: true, seen: vec!["http://localhost:3000/".into()], ..Here::default() };
        assert_eq!(cmd(resolve("web.local", "open the page", &seen)), "powershell.exe -NoProfile -Command 'Start-Process '\\''http://localhost:3000/'\\'''");
    }

    #[test]
    fn ports_and_apps() {
        let a = resolve("sys.port_kill", "port 5173 is stuck, kill it", &Here::default());
        assert!(matches!(&a, Act::Run { cmd, risky: true, .. } if cmd == "lsof -ti tcp:5173 -sTCP:LISTEN | xargs kill"), "{a:?}");
        assert_eq!(cmd(resolve("sys.port_who", "who uses port 8080", &Here::default())), "lsof -nP -iTCP:8080 -sTCP:LISTEN");
        let h = Here { apps: vec!["Spotify".into(), "Slack".into(), "Google Chrome".into()], ..Here::default() };
        assert_eq!(cmd(resolve("sys.app_open", "launch slack for me", &h)), "open -a \"Slack\"");
        assert_eq!(cmd(resolve("sys.app_open", "open chrome", &h)), "open -a \"Google Chrome\"");
        assert!(matches!(resolve("sys.app_open", "open figma", &h), Act::Ask(_)));
    }

    #[test]
    fn project_tools_and_projects() {
        let h = Here { tools: HashMap::from([("run".to_string(), "bun run dev".to_string())]), projects: vec!["/u/p/notes-app".into(), "/u/p/orbit".into()], ..Here::default() };
        assert_eq!(cmd(resolve("project.run", "spin it up", &h)), "bun run dev");
        assert!(matches!(resolve("project.test", "run the tests", &h), Act::Ask(_)));
        assert_eq!(resolve("project.open", "take me to my notes app", &h), Act::Open("/u/p/notes-app".into()));
        assert_eq!(resolve("session.move", "move this chat to my notes app", &h), Act::Move("/u/p/notes-app".into()));
        assert!(matches!(resolve("session.move", "move this chat somewhere", &h), Act::Ask(_)));
        let mine = Here { projects: vec!["/u/Projects/beta-tool".into(), "/u/Projects/beta".into()], ..Here::default() };
        assert_eq!(resolve("session.move", "move this chat to actual projects beta-tool", &mine), Act::Move("/u/Projects/beta-tool".into()));
    }

    #[test]
    fn web_and_files_carry_their_words() {
        let h = Here::default();
        assert_eq!(cmd(resolve("web.search", "google how to exit vim", &h)), "open \"https://www.google.com/search?q=how%20to%20exit%20vim\"");
        assert_eq!(cmd(resolve("web.url", "open news.ycombinator.com", &h)), "open \"https://news.ycombinator.com\"");
        assert_eq!(cmd(resolve("files.mkdir", "create a folder called assets", &h)), "mkdir -p \"assets\"");
        assert!(cmd(resolve("files.find", "find the readme file", &h)).starts_with("find . -iname \"*readme*\""));
        let kit = Here { folder: "/u/Desktop/umber-kit copy".into(), ..Here::default() };
        assert_eq!(cmd(resolve("files.zip", "zip this", &kit)), "zip -rq \"../umber-kit copy.zip\" . -x 'node_modules/*' '.git/*' && open -R \"../umber-kit copy.zip\"");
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

    #[test]
    fn a_taught_phrase_is_understood_next_time() {
        assert_ne!(matcher().pick("yeet the code to the cloud").map(|r| r.id).ok(), Some("git.push".into()));
        let m = Matcher::with(&[("yeet the code to the cloud".into(), "git.push".into())]);
        assert_eq!(m.pick("yeet my code to the cloud").map(|r| r.id).ok(), Some("git.push".into()));
    }

    #[test]
    fn unsure_offers_the_three_closest() {
        let m = matcher();
        let top = m.pick("open").unwrap_err();
        assert!(top.len() <= 3 && !top.is_empty(), "{top:?}");
        assert!(m.pick("kill port").is_err(), "a kill needs its port");
    }
}
