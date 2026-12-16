use crate::intent::matcher::FILLER;
use crate::os::{machine, no_git, open, open_app, plain, port_kill, port_who, quit_app, quoted, sh_arg, zip};
use serde::Serialize;
use std::collections::HashMap;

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

fn trim_token(w: &str) -> &str {
    w.trim_matches(|c: char| ",;!?\"'()".contains(c)).trim_end_matches('.')
}

pub(crate) fn tokens(text: &str) -> Vec<String> {
    text.to_lowercase().split_whitespace().map(|w| trim_token(w).to_string()).filter(|w| !w.is_empty()).collect()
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
    text.split_whitespace().map(trim_token).find(|w| {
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::intent::matcher::INTENTS;

    #[test]
    fn a_token_loses_surrounding_punctuation_and_a_trailing_period() {
        assert_eq!(trim_token("(\"example.com.\")"), "example.com");
        assert_eq!(trim_token("(x)."), "x)");
        assert_eq!(trim_token("main,"), "main");
        assert_eq!(trim_token("v1.2."), "v1.2");
        assert_eq!(trim_token("?!"), "");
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
            win: false,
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
        let all: Vec<serde_json::Value> = serde_json::from_str(INTENTS).unwrap();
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
        let all: Vec<serde_json::Value> = serde_json::from_str(INTENTS).unwrap();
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
}
