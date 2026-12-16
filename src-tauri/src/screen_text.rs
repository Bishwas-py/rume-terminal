use crate::os::{is_abs, slash};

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

#[cfg(test)]
mod tests {
    use super::*;


    #[test]
    fn printed_paths_come_out_of_terminal_text() {
        let out = "\x1b[34m/private/tmp/s/tiny.png\x1b[0m\r\nsaved to `~/Desktop/cut.webp`. and (/a/b/notes.md), not /usr/bin or 3/4";
        assert_eq!(printed_paths(out), ["/private/tmp/s/tiny.png", "~/Desktop/cut.webp", "/a/b/notes.md"].map(crate::os::slash));
    }

}
