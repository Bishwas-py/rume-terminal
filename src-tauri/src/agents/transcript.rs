use crate::paths::path_slug;
use crate::screen_text::printed_paths;
use crate::short_text::one_line;
use crate::os::Slash;
use serde_json::Value;
use std::path::Path;

fn lines(jsonl: &str) -> impl DoubleEndedIterator<Item = Value> + '_ {
    jsonl.lines().filter_map(|l| serde_json::from_str(l).ok())
}

// ponytail: reads the last 256 KB of a transcript, where agents keep re-appending titles; a session whose titles sit only earlier falls back to its last prompt.
pub fn tail(path: &Path) -> Option<String> {
    use std::io::{Read, Seek, SeekFrom};
    let mut f = std::fs::File::open(path).ok()?;
    let len = f.metadata().ok()?.len();
    f.seek(SeekFrom::Start(len.saturating_sub(256 * 1024))).ok()?;
    let mut buf = Vec::new();
    f.read_to_end(&mut buf).ok()?;
    Some(String::from_utf8_lossy(&buf).into_owned())
}

pub fn head(path: &Path) -> Option<String> {
    use std::io::Read;
    let mut buf = Vec::new();
    std::fs::File::open(path).ok()?.take(64 * 1024).read_to_end(&mut buf).ok()?;
    Some(String::from_utf8_lossy(&buf).into_owned())
}

fn cwds(jsonl: &str) -> impl Iterator<Item = String> + '_ {
    lines(jsonl).filter_map(|v| v["cwd"].as_str().map(String::from))
}

pub fn cwd_filed_as(jsonl: &str, dir_name: &str) -> Option<String> {
    cwds(jsonl).find_map(|c| Path::new(&c).ancestors().map(|a| a.slash()).find(|a| path_slug(a) == dir_name))
}

pub fn transcript_cwd(jsonl: &str) -> Option<String> {
    cwds(jsonl).next().map(|c| crate::os::slash(&c))
}

fn session_names(jsonl: &str) -> [Option<String>; 3] {
    let mut out = [None, None, None];
    for v in lines(jsonl) {
        match v["type"].as_str() {
            Some("custom-title") => out[0] = v["customTitle"].as_str().map(one_line),
            Some("ai-title") => out[1] = v["aiTitle"].as_str().map(one_line),
            Some("last-prompt") => out[2] = v["lastPrompt"].as_str().map(one_line),
            _ => {}
        }
    }
    out
}

pub fn session_title(jsonl: &str) -> Option<String> {
    let [mine, ai, _] = session_names(jsonl);
    mine.or(ai)
}

pub fn session_name(jsonl: &str) -> String {
    let [mine, ai, ask] = session_names(jsonl);
    mine.or(ai).or(ask).unwrap_or_default()
}

pub fn live_session_name(json: &str) -> Option<String> {
    let v: Value = serde_json::from_str(json).ok()?;
    if v["nameSource"] == "derived" {
        return None;
    }
    Some(one_line(v["name"].as_str()?)).filter(|n| !n.is_empty())
}

fn texts(content: &Value) -> String {
    content.as_array().into_iter().flatten().filter(|c| c["type"] == "text").filter_map(|c| c["text"].as_str()).collect()
}

pub fn last_reply(jsonl: &str) -> Option<String> {
    lines(jsonl).rev().filter(|v| v["type"] == "assistant").map(|v| texts(&v["message"]["content"])).find(|t| !t.trim().is_empty())
}

pub fn last_asks(jsonl: &str, n: usize) -> Vec<String> {
    let typed = |v: &Value| v["type"] == "user" && v.get("permissionMode").is_some() && v["isMeta"] != true && v["isCompactSummary"] != true
        && v["origin"]["kind"].as_str().is_none_or(|k| k == "human");
    let mut asks: Vec<String> = lines(jsonl).rev()
        .filter(typed)
        .filter_map(|v| {
            let c = &v["message"]["content"];
            let text = c.as_str().map(String::from).unwrap_or_else(|| texts(c));
            (!text.is_empty()).then(|| text.chars().take(300).collect())
        })
        .take(n)
        .collect();
    asks.reverse();
    asks
}

pub fn written_paths(path: &Path) -> Vec<String> {
    use std::io::BufRead;
    let Ok(f) = std::fs::File::open(path) else { return Vec::new() };
    let calls: String = std::io::BufReader::new(f).lines().map_while(Result::ok)
        .filter(|l| l.contains("\"tool_use\""))
        .map(|l| l + "\n")
        .collect();
    paths_in_calls(&calls)
}

fn paths_in_calls(jsonl: &str) -> Vec<String> {
    fn strings<'a>(v: &'a Value, out: &mut Vec<&'a str>) {
        match v {
            Value::String(s) => out.push(s),
            Value::Array(a) => a.iter().for_each(|x| strings(x, out)),
            Value::Object(o) => o.values().for_each(|x| strings(x, out)),
            _ => {}
        }
    }
    let mut out: Vec<String> = Vec::new();
    for v in lines(jsonl).rev().filter(|v| v["type"] == "assistant") {
        for call in v["message"]["content"].as_array().into_iter().flatten().filter(|c| c["type"] == "tool_use") {
            let mut found = Vec::new();
            strings(&call["input"], &mut found);
            for p in found.iter().flat_map(|t| printed_paths(t)) {
                if !out.contains(&p) { out.push(p); }
            }
        }
    }
    out
}

pub fn last_block(reply: &str) -> Option<String> {
    let (mut open, mut last): (Option<Vec<&str>>, Option<Vec<&str>>) = (None, None);
    for line in reply.lines() {
        if line.trim_start().starts_with("```") {
            match open.take() {
                Some(body) => last = Some(body),
                None => open = Some(Vec::new()),
            }
        } else if let Some(body) = open.as_mut() {
            body.push(line);
        }
    }
    last.map(|b| b.join("\n"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sessions_folder_comes_from_where_it_ran() {
        assert_eq!(transcript_cwd("{\"type\":\"user\",\"cwd\":\"/p/a\"}\n{\"type\":\"ai-title\"}\nnot json").as_deref(), Some("/p/a"));
        assert_eq!(transcript_cwd("{\"partial line\n{\"cwd\":\"/p/a\"}\n{\"cwd\":\"/p/a/src\"}").as_deref(), Some("/p/a"));
        let wandered = "{\"cwd\":\"/home/me\"}\n{\"cwd\":\"/home/me/beta.tool/src\"}\n{\"cwd\":\"/home/me/beta.tool\"}\n{\"cwd\":\"/home/me/beta.tool/src\"}";
        assert_eq!(cwd_filed_as(wandered, "-home-me-beta-tool").as_deref(), Some("/home/me/beta.tool"));
        assert_eq!(cwd_filed_as(wandered, "-nowhere"), None);
        assert_eq!(cwd_filed_as("{\"cwd\":\"/home/me/beta.tool/src/lib\"}", "-home-me-beta-tool").as_deref(), Some("/home/me/beta.tool"));
    }

    #[test]
    fn files_an_agent_wrote_come_from_its_tool_calls_newest_first() {
        let call = |input: &str| format!("{{\"type\":\"assistant\",\"message\":{{\"content\":[{{\"type\":\"tool_use\",\"input\":{input}}}]}}}}\n");
        let jsonl = [
            call(r#"{"file_path":"/p/beta/shots/a.webp","content":"x"}"#),
            "{\"type\":\"user\",\"message\":{\"content\":\"see /p/beta/said.png\"}}\n".into(),
            call(r#"{"command":"cwebp in.png -o /p/beta/media/b.webp && ls"}"#),
            call(r#"{"file_path":"/p/beta/shots/a.webp"}"#),
            "{\"partial".into(),
        ].concat();
        let file = tempfile::NamedTempFile::new().unwrap();
        std::fs::write(file.path(), &jsonl).unwrap();
        assert_eq!(written_paths(file.path()), ["/p/beta/shots/a.webp", "/p/beta/media/b.webp"].map(crate::os::slash));
    }

    #[test]
    fn a_file_read_stays_found_after_its_large_result() {
        let call = "{\"type\":\"assistant\",\"message\":{\"content\":[{\"type\":\"tool_use\",\"input\":{\"file_path\":\"/p/beta/shot.png\"}}]}}\n";
        let image = format!("{{\"type\":\"user\",\"message\":{{\"content\":[{{\"type\":\"tool_result\",\"content\":\"{}\"}}]}}}}\n", "A".repeat(600 * 1024));
        let file = tempfile::NamedTempFile::new().unwrap();
        std::fs::write(file.path(), format!("{call}{image}")).unwrap();
        assert_eq!(written_paths(file.path()), [crate::os::slash("/p/beta/shot.png")]);
    }

    #[test]
    fn the_last_things_asked_skip_tool_results_and_come_newest_last() {
        let said = |extra: &str, content: &str| format!("{{\"type\":\"user\",{extra}\"message\":{{\"content\":{content}}}}}\n");
        let user = |content: &str| said(r#""permissionMode":"default","origin":{"kind":"human"},"#, content);
        let jsonl = [
            user(r#""first ask""#),
            user(r#"[{"type":"tool_result","content":"ok"}]"#),
            said(r#""permissionMode":"default","#, r#"[{"type":"text","text":"second ask"}]"#),
            "{\"type\":\"assistant\",\"message\":{\"content\":[{\"type\":\"text\",\"text\":\"sure\"}]}}\n".into(),
            user(r#""third ask""#),
            said(r#""isMeta":true,"#, r#"[{"type":"text","text":"skill body"}]"#),
            said("", r#"[{"type":"text","text":"[Request interrupted by user]"}]"#),
            said(r#""isCompactSummary":true,"#, r#""summary of earlier""#),
            said(r#""permissionMode":"default","origin":{"kind":"task-notification"},"#, r#""<task-notification>done</task-notification>""#),
        ].concat();
        assert_eq!(last_asks(&jsonl, 2), vec!["second ask", "third ask"]);
    }

    #[test]
    fn the_last_block_comes_from_the_agents_last_reply() {
        let line = |kind: &str, content: &str| format!("{{\"type\":\"{kind}\",\"message\":{{\"content\":{content}}}}}\n");
        let jsonl = [
            line("assistant", r#"[{"type":"text","text":"older reply"}]"#),
            line("user", r#"[{"type":"text","text":"give me the steps"}]"#),
            line("assistant", r#"[{"type":"text","text":"Paste this:\n\n```\nfirst\n  second\n```\n\nand also\n\n```sh\nls -la\n```\nDone."}]"#),
            line("assistant", r#"[{"type":"tool_use","name":"Bash"}]"#),
            "{\"partial".into(),
        ].concat();
        let reply = last_reply(&jsonl).unwrap();
        assert!(reply.starts_with("Paste this:"));
        assert_eq!(last_block(&reply).as_deref(), Some("ls -la"));
        assert_eq!(last_block("```\nfirst\n  second\n```").as_deref(), Some("first\n  second"));
        assert_eq!(last_block("no fences, just words"), None);
        assert_eq!(last_block("it copies the last ``` block.\n\nNo real fence here."), None);
        assert_eq!(last_block("it copies the last ``` block.\n\nRun this:\n\n```\nmake all\n```\n").as_deref(), Some("make all"));
        assert_eq!(last_block("  ```sh\n  ls\n  ```").as_deref(), Some("  ls"));
        assert_eq!(last_reply("{\"type\":\"user\",\"message\":{\"content\":\"hi\"}}"), None);
    }

    #[test]
    fn a_running_sessions_name_comes_from_its_live_file() {
        assert_eq!(live_session_name(r#"{"pid":1,"name":"rumeproject","nameSource":"user"}"#).as_deref(), Some("rumeproject"));
        assert_eq!(live_session_name(r#"{"pid":1,"name":"  Rume project Windows migration ","nameSource":"auto"}"#).as_deref(), Some("Rume project Windows migration"));
        assert_eq!(live_session_name(r#"{"pid":1,"name":"rume-terminal-27","nameSource":"derived"}"#), None);
        assert_eq!(live_session_name(r#"{"pid":1,"name":""}"#), None);
        assert_eq!(live_session_name(r#"{"pid":1}"#), None);
        assert_eq!(live_session_name("not json"), None);
    }

    #[test]
    fn session_name_prefers_the_users_own_then_claudes() {
        let ai = r#"{"type":"ai-title","aiTitle":"Rume macOS app icon"}"#;
        let mine = r#"{"type":"custom-title","customTitle":"icon work"}"#;
        let ask = r#"{"type":"last-prompt","lastPrompt":"make it   full plz"}"#;
        assert_eq!(session_name(&format!("{ask}\n{ai}")), "Rume macOS app icon");
        assert_eq!(session_name(&format!("{mine}\n{ai}\n{ask}")), "icon work");
        assert_eq!(session_name(ask), "make it full plz");
        assert_eq!(session_name("not json\n"), "");
        assert_eq!(session_title(&format!("{ask}\n{ai}")).as_deref(), Some("Rume macOS app icon"));
        assert_eq!(session_title(ask), None);
    }
}
