// Run with: cargo test --release -- --ignored budget
use crate::agents::sessions::{parse_history, session_hits, Kept, Prompt};
use crate::files::rank_files;
use crate::search::{search, Item};
use crate::shell_history::replay;
use crate::storage::activity::Event;
use crate::terminal::suggestions::suggest;
use crate::terminal::typed_line::feed_input;
use std::collections::HashMap;
use std::hint::black_box;
use std::path::PathBuf;
use std::time::{Duration, Instant};

fn within<T>(budget_ms: u64, f: impl FnOnce() -> T) -> T {
    let start = Instant::now();
    let out = black_box(f());
    let took = start.elapsed();
    assert!(took <= Duration::from_millis(budget_ms), "took {took:?}, budget {budget_ms} ms");
    out
}

const WORDS: &[&str] = &["login", "page", "fix", "build", "deploy", "search", "theme", "sidebar", "tests", "api", "cache", "docs"];

fn phrase(i: usize) -> String {
    (0..6).map(|k| WORDS[(i * 7 + k * 3) % WORDS.len()]).collect::<Vec<_>>().join(" ")
}

#[test]
#[ignore]
fn budget_feed_input_one_megabyte_of_typing() {
    let data: String = (0..20_000).map(|i| format!("{}\x7f\x1b[D\r", phrase(i))).collect();
    let mut line = String::new();
    within(50, || data.as_bytes().chunks(64).filter_map(|c| feed_input(&mut line, std::str::from_utf8(c).unwrap_or(""))).count());
}

#[test]
#[ignore]
fn budget_search_twenty_thousand_items() {
    let items: Vec<Item> = (0..20_000).map(|i| Item { kind: "prompt".into(), title: phrase(i), sub: phrase(i + 1), folder: format!("/p/app{}", i % 200), path: None }).collect();
    within(100, || search(&items, "fix the login page", 20).len());
}

#[test]
#[ignore]
fn budget_session_hits_twenty_thousand_prompts() {
    let prompts: Vec<Prompt> = (0..20_000).map(|i| Prompt { folder: format!("/p/app{}", i % 200), text: phrase(i), at: i as u64, session: format!("s{}", i % 2_000) }).collect();
    let kept: HashMap<String, Kept> = (0..2_000).map(|i| (format!("s{i}"), Kept { harness: "claude".into(), title: Some(phrase(i)), folder: format!("/p/app{}", i % 200), at: i as u64, first: Some(phrase(i + 3)) })).collect();
    within(200, || session_hits(&prompts, &kept, "login page tests", 10).len());
}

#[test]
#[ignore]
fn budget_rank_files_one_hundred_thousand_paths() {
    let files: Vec<(String, u64)> = (0..100_000).map(|i| (format!("src/{}/{}_{i}.ts", WORDS[i % WORDS.len()], WORDS[(i / 7) % WORDS.len()]), i as u64)).collect();
    within(150, || rank_files(&files, "login page", 50).len());
}

#[test]
#[ignore]
fn budget_suggest_over_twenty_thousand_commands() {
    let cmds = ["npm run dev", "git status", "cargo test", "make build", "git pull", "bun install", "npm test", "docker compose up"];
    let events: Vec<Event> = (0..20_000).map(|i| Event { at: i as u64 * 60_000, folder: format!("/p/app{}", i % 50), cmd: Some(format!("{} {}", cmds[i % cmds.len()], i % 13)) }).collect();
    within(200, || suggest(&events, "/p/app7", Some("git status 1"), 20_000 * 60_000, 4).len());
}

#[test]
#[ignore]
fn budget_parse_history_fifty_thousand_lines() {
    let jsonl: String = (0..50_000).map(|i| format!("{{\"display\":\"{}\",\"timestamp\":{i},\"project\":\"/p/app{}\",\"sessionId\":\"s{}\"}}\n", phrase(i), i % 200, i % 2_000)).collect();
    within(300, || parse_history(&jsonl).1.len());
}

#[test]
#[ignore]
fn budget_replay_twenty_thousand_shell_lines() {
    let home = crate::test_folders::dir_with(&[]);
    for n in ["app", "api", "docs"] {
        std::fs::create_dir_all(home.path().join("p").join(n)).unwrap();
    }
    let known: Vec<PathBuf> = ["app", "api", "docs"].iter().map(|n| home.path().join("p").join(n)).collect();
    let cmds: Vec<(u64, String)> = (0..20_000).map(|i| (i as u64 * 1_000, if i % 10 == 0 { format!("cd ~/p/{}", ["app", "api", "docs"][i % 3]) } else { format!("npm run {}", WORDS[i % WORDS.len()]) })).collect();
    within(200, || replay(&cmds, home.path(), &known).len());
}
