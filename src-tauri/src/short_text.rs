pub fn one_line(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_line_collapses_every_run_of_whitespace_to_one_space() {
        assert_eq!(one_line("  git \t status\n --short  "), "git status --short");
        assert_eq!(one_line(" \n\t "), "");
    }

    #[test]
    fn about_is_capped_on_a_word_boundary() {
        assert_eq!(cap_about("mac-first notes app", 32), "mac-first notes app");
        assert_eq!(cap_about("svelte starter project scaffolded with sv create and more", 32), "svelte starter project");
        assert_eq!(cap_about("  \"Paper Trail.\"\nsecond line", 32), "paper trail");
        assert_eq!(cap_about("averyveryverylongsinglewordthatneverends", 32), "");
        assert_eq!(cap_about("none\n\nThe notes only describe a template.", 32), "");
    }

}
