use crate::agents::registry;
use crate::agents::tabs::{live_agent, shell_of};
use crate::agents::transcript;
use crate::os;
use crate::paths::{name_of, nearest_dir};
use crate::search::Item;
use crate::system::programs::{find_bin, short_error};
use crate::git::git_in;
use crate::os::Slash;
use crate::paths::{dir_entries, home, or_home};
use crate::secrets::masked;
use crate::state::App;
use crate::system::process::off_main;
use crate::system::programs::{bin_dirs, shell_name};
use std::io::{Read, Write};
use std::path::Path;
use std::time::{Duration, Instant};
use tauri::State;

pub(crate) fn harness() -> String {
    registry::first_installed_that_answers(&bin_dirs()).map_or_else(shell_name, |h| h.bin.to_string())
}

pub(crate) fn harness_args(h: &str) -> Vec<&'static str> {
    registry::named(h).map(|x| x.ask.to_vec()).unwrap_or_default()
}

pub(crate) fn answer_args(h: &str) -> Vec<&'static str> {
    registry::named(h).map(|x| x.answer.to_vec()).unwrap_or_default()
}

fn answering() -> impl Iterator<Item = &'static registry::Harness> {
    registry::ALL.iter().filter(|h| !h.ask.is_empty())
}

pub(crate) fn answers(bin: &Path, args: &[&str], prompt: &str, limit: Duration) -> bool {
    let Ok(mut child) = os::command(bin).args(args)
        .env("PATH", std::env::join_paths(bin_dirs()).unwrap_or_default())
        .stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::null())
        .spawn() else { return false };
    if let Some(mut i) = child.stdin.take() {
        let _ = i.write_all(format!("{}{prompt}", registry::ASKED_BY_RUME).as_bytes());
    }
    let start = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(s)) => {
                let mut out = String::new();
                let _ = child.stdout.take().map(|mut o| o.read_to_string(&mut out));
                return s.success() && !out.trim().is_empty();
            }
            Ok(None) if start.elapsed() < limit => std::thread::sleep(Duration::from_millis(100)),
            _ => { let _ = child.kill(); return false; }
        }
    }
}

#[tauri::command]
pub(crate) async fn ready_harness(st: State<'_, App>) -> Result<Option<String>, ()> {
    if let Some(r) = st.ready.lock().unwrap().clone() {
        return Ok(r);
    }
    let found = off_main(|| {
        let dirs = bin_dirs();
        answering().find(|h| find_bin(h.bin, &dirs).is_some_and(|b| answers(&b, h.ask, "Reply with the single word: ok", Duration::from_secs(40)))).map(|h| h.bin.to_string())
    }).await.unwrap_or(None);
    *st.ready.lock().unwrap() = Some(found.clone());
    Ok(found)
}

fn run_harness(h: &str, prompt: &str, args: &[&str], dir: &Path) -> Result<String, String> {
    let dirs = bin_dirs();
    let bin = find_bin(h, &dirs).ok_or_else(|| format!("{h} is not installed"))?;
    let mut child = os::command(bin)
        .args(args)
        .env("PATH", std::env::join_paths(&dirs).unwrap_or_default())
        .current_dir(dir)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .map_err(|e| short_error(h, &e.to_string()))?;
    child.stdin.take().ok_or("no stdin")?.write_all(format!("{}{prompt}", registry::ASKED_BY_RUME).as_bytes()).map_err(|e| e.to_string())?;
    let out = child.wait_with_output().map_err(|e| short_error(h, &e.to_string()))?;
    if !out.status.success() {
        return Err(short_error(h, &String::from_utf8_lossy(&out.stderr)));
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

fn ask_with(h: &str, prompt: &str, args_for: fn(&str) -> Vec<&'static str>, dir: &Path) -> Result<String, String> {
    run_harness(h, prompt, &args_for(h), dir).or_else(|first| {
        answering().filter(|o| o.bin != h).find_map(|o| run_harness(o.bin, prompt, &args_for(o.bin), dir).ok()).ok_or(first)
    })
}

pub(crate) fn ask_harness(h: &str, prompt: &str) -> Result<String, String> {
    ask_with(h, prompt, harness_args, &home())
}

pub(crate) async fn ask_off_main(harness: String, prompt: String) -> Result<String, String> {
    off_main(move || ask_harness(&harness, &prompt)).await?
}

pub(crate) fn ask_only(h: &str, prompt: &str, dir: &Path) -> Result<String, String> {
    ask_with(h, prompt, answer_args, dir)
}

pub(crate) fn bullets(items: &[String]) -> String {
    items.iter().map(|c| format!("- {c}\n")).collect()
}

#[tauri::command]
pub(crate) async fn ask(query: String, snippets: Vec<Item>, harness: String) -> Result<(String, Option<String>), String> {
    let mut folders: Vec<String> = snippets.iter().take(15).map(|s| s.folder.clone()).filter(|f| !f.is_empty()).collect();
    folders.dedup();
    let said = ask_snippets(query, snippets, harness).await?;
    let folder = named_folder(&said, &folders);
    Ok((said, folder))
}

#[derive(Default)]
pub(crate) struct Tab {
    pub(crate) agent: String,
    pub(crate) asked: Vec<String>,
    pub(crate) screen: String,
}

pub(crate) fn qq_prompt(query: &str, folder: &str, here: &str, cmds: &[String], prompts: &[String], doing: &str, tab: &Tab) -> String {
    let machine = os::MACHINE;
    let mut p = format!(
        "Quick question from someone working in a {machine} terminal. Answer it.\n\
         Question: {query}\n\n\
         How to answer: plain English, two to four short lines, the answer first. \
         No preamble, no recap, no headings, and no lists unless they ask for a list of things. Use a technical word only when the answer cannot be said without it, \
         and then say what it means in a few words. If the context below does not cover it, look it up: read files, \
         or run read-only git and gh commands such as `git worktree list` or `gh pr list`. Never change or create anything.\n\
         Formatting: wrap file names and short code inside a sentence in `backticks`. Put a path, command or snippet \
         they would copy on its own line in a ``` block, never wrapped across lines. Bold the one most important phrase with **double stars**. Nothing else.\n\
         Words like \"this session\", \"current session\", \"active session\", \"this work\", \"this run\" or \"this\" mean \
         the active tab below, not the folder as a whole.\n\n"
    );
    if !tab.agent.is_empty() || !tab.screen.is_empty() {
        p += "The active tab, the one they are looking at:\n";
        if !tab.agent.is_empty() {
            p += &format!("Running {} there.\n", tab.agent);
        }
        if !tab.asked.is_empty() {
            p += &format!("What they asked it most recently, oldest first:\n{}", bullets(&tab.asked));
        }
        if !tab.screen.is_empty() {
            p += &format!("On its screen now:\n{}\n", tab.screen);
        }
        p += "\n";
    }
    p += &format!("The folder around it, use it when it helps:\nFolder: {folder}\n");
    if !doing.is_empty() {
        p += &format!("Running: {doing}\n");
    }
    if !here.is_empty() {
        p += &format!("{here}\n");
    }
    if !cmds.is_empty() {
        p += &format!("Recent commands here:\n{}\n", bullets(cmds));
    }
    if !prompts.is_empty() {
        p += &format!("Last prompts they gave an AI here:\n{}\n", bullets(prompts));
    }
    p
}

#[tauri::command]
pub(crate) async fn quick_question(st: State<'_, App>, query: String, folder: String, harness: String, doing: String, tab: String, screen: String) -> Result<String, String> {
    let folder = or_home(folder);
    let cmds: Vec<String> = st.events.lock().unwrap().iter().rev().filter(|e| e.folder == folder).filter_map(|e| e.cmd.clone()).take(8).collect();
    let prompts: Vec<String> = st.prompts.lock().unwrap().iter().rev().filter(|p| p.folder == folder).map(|p| p.text.chars().take(200).collect()).take(3).collect();
    let shell = shell_of(&st, &tab);
    off_main(move || {
        let here = folder_context(Path::new(&folder));
        let mut active = Tab { screen, ..Tab::default() };
        if let Ok((agent, pid)) = live_agent(shell) {
            active.asked = agent.live_transcript(&home(), pid).map(|t| transcript::last_asks(&t, 3)).unwrap_or_default();
            active.agent = agent.bin.into();
        }
        let dir = nearest_dir(Path::new(&folder));
        ask_only(&harness, &qq_prompt(&query, &format!("{} ({})", name_of(&folder), dir.display()), &here, &cmds, &prompts, &doing, &active), &dir)
    })
    .await?
}

async fn ask_snippets(query: String, snippets: Vec<Item>, harness: String) -> Result<String, String> {
    let list: String = snippets
        .iter()
        .take(15)
        .enumerate()
        .map(|(i, s)| format!("{}. [{}] {} (folder: {}) {}\n", i + 1, s.kind, s.title, name_of(&s.folder), s.sub))
        .collect();
    let prompt = format!(
        "Someone is searching their own past work on this Mac.\nQuestion: {query}\n\nClosest matches from a local search:\n{list}\nAnswer in one or two plain sentences: which folder, and what was done there. If nothing fits, say so. No markdown."
    );
    ask_off_main(harness, prompt).await
}

pub fn named_folder(answer: &str, folders: &[String]) -> Option<String> {
    let said = answer.to_lowercase();
    folders.iter()
        .filter_map(|f| said.find(&name_of(f).to_lowercase()).map(|at| (at, f)))
        .min_by_key(|(at, _)| *at)
        .map(|(_, f)| f.clone())
}

pub(crate) fn folder_context(dir: &Path) -> String {
    let git = git_in(dir);
    let mut parts: Vec<String> = Vec::new();
    let status = git(&["status", "--short", "--branch"]);
    if !status.is_empty() {
        parts.push(format!("git status:\n{}", status.lines().take(40).collect::<Vec<_>>().join("\n")));
        let diff = git(&["diff", "HEAD", "--stat"]);
        if !diff.is_empty() {
            parts.push(format!("changes:\n{diff}"));
            let full = git(&["diff", "HEAD"]);
            parts.push(format!("diff (start):\n{}", full.chars().take(3000).collect::<String>()));
        }
        let remotes: Vec<String> = git(&["remote", "-v"]).lines().filter(|l| l.ends_with("(fetch)")).map(|l| masked(l.trim_end_matches(" (fetch)")).replace('\t', " ")).collect();
        if !remotes.is_empty() {
            parts.push(format!("remotes:\n{}", remotes.join("\n")));
        }
        let last = git(&["log", "-3", "--oneline"]);
        if !last.is_empty() {
            parts.push(format!("recent commits:\n{last}"));
        }
    }
    let mut files: Vec<String> = dir_entries(dir)
        .map(|e| e.file_name().slash()).filter(|n| !n.starts_with('.')).collect();
    files.sort();
    files.truncate(40);
    parts.push(format!("files: {}", files.join(", ")));
    parts.join("\n\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quick_questions_can_look_things_up_but_never_change_anything() {
        let args = answer_args("claude");
        let claude = args.join(" ");
        let tools = claude.split("--tools ").nth(1).unwrap().split(' ').next().unwrap();
        for bad in ["Edit", "Write", "NotebookEdit", "Task"] {
            assert!(!tools.contains(bad), "{bad} in {tools}");
        }
        let allowed = args.iter().skip_while(|a| **a != "--allowedTools").nth(1).unwrap();
        assert!(allowed.contains("Bash(git worktree list:*)") && allowed.contains("Bash(gh pr list:*)"), "{allowed}");
        for broad in ["Bash(git:*)", "Bash(gh:*)", "Bash(*)", "Bash(git branch:*)", "Bash(git tag:*)", "Bash(git remote:*)", "Bash(git worktree:*)"] {
            assert!(!allowed.split(',').any(|a| a == broad), "{broad} would let a quick question change things");
        }
        assert!(claude.starts_with("-p "));
        let codex = answer_args("codex");
        assert_eq!(codex.first(), Some(&"exec"));
        assert_eq!(codex.last(), Some(&"-"));
        assert!(codex.windows(2).any(|w| w == ["--sandbox", "read-only"]));
    }

    #[test]
    fn quick_questions_carry_the_moment_and_the_plain_style() {
        let tab = Tab { agent: "claude".into(), asked: vec!["port the app to windows".into()], screen: "$ python train.py\nepoch 3/10 loss 0.41".into() };
        let p = qq_prompt("what is this run doing", "beta-tool", "branch main, 2 files changed", &["bun run tauri build".into()], &["fix the tooltip".into()], "claude in tab 2", &tab);
        for part in ["what is this run doing", "beta-tool","branch main, 2 files changed", "bun run tauri build", "fix the tooltip", "claude in tab 2",
            "port the app to windows", "epoch 3/10 loss 0.41", "this session", "this work"] {
            assert!(p.contains(part), "{part}");
        }
        assert!(p.find("epoch 3/10").unwrap() < p.find("branch main").unwrap(), "the active tab comes before the folder");
        assert!(p.contains("plain English") && p.contains("two to four"));
        let bare = qq_prompt("what is a mutex", "~", "", &[], &[], "", &Tab::default());
        assert!(!bare.contains("Recent commands") && !bare.contains("Last prompts") && !bare.contains("On its screen"));
    }

    #[test]
    #[cfg(unix)] // fakes an agent with a shell script
    fn a_harness_counts_only_when_it_answers_in_time() {
        let t = std::time::Duration::from_secs(2);
        assert!(answers(Path::new("/bin/cat"), &[], "ok", t));
        assert!(!answers(Path::new("/usr/bin/false"), &[], "ok", t));
        assert!(!answers(Path::new("/usr/bin/true"), &[], "ok", t));
        assert!(!answers(Path::new("/bin/sleep"), &["5"], "ok", t));
        assert!(!answers(Path::new("/no/such/bin"), &[], "ok", t));
    }

    #[test]
    fn folder_context_shows_uncommitted_work_and_files() {
        let d = tempfile::tempdir().unwrap();
        let git = |args: &[&str]| { os::command("git").args(args).current_dir(d.path()).output().unwrap(); };
        git(&["init", "-q", "-b", "main"]);
        git(&["remote", "add", "origin", "https://code.acme.test/acme/alpha.git"]);
        git(&["remote", "add", "mirror", "https://sam:secret123@git.example.com/alpha.git"]);
        std::fs::write(d.path().join("notes.txt"), "first line\n").unwrap();
        let ctx = folder_context(d.path());
        assert!(ctx.contains("origin https://code.acme.test/acme/alpha.git"), "{ctx}");
        assert!(ctx.contains("mirror https://***@git.example.com/alpha.git"), "{ctx}");
        assert!(!ctx.contains("secret123"), "{ctx}");
        assert!(ctx.contains("main"), "{ctx}");
        assert!(ctx.contains("?? notes.txt"), "{ctx}");
        assert!(ctx.contains("files: notes.txt"), "{ctx}");
        let plain = tempfile::tempdir().unwrap();
        std::fs::write(plain.path().join("a.md"), "x").unwrap();
        assert_eq!(folder_context(plain.path()), "files: a.md");
    }

    #[test]
    fn answer_opens_the_folder_it_names_first() {
        let folders = ["/p/alpha.site".to_string(), "/p/beta-tool".into(), "/p/gamma".into()];
        let said = "Most likely the gamma folder, where X was done. The other candidate is beta-tool.";
        assert_eq!(named_folder(said, &folders), Some("/p/gamma".into()));
        assert_eq!(named_folder("Nothing fits that.", &folders), None);
        assert_eq!(named_folder("It is in Beta-Tool.", &folders), Some("/p/beta-tool".into()));
    }
}