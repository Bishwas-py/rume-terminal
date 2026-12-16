pub fn run_key(folder: &str, cmd: &str) -> String {
    format!("{} :: {}", folder.trim_end_matches('/'), cmd.split_whitespace().collect::<Vec<_>>().join(" "))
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

    #[test]
    fn same_command_in_same_folder_shares_one_key() {
        assert_eq!(run_key("/p/app", "npm  run   dev "), run_key("/p/app", "npm run dev"));
        assert_eq!(run_key("/p/app/", "git push"), run_key("/p/app", "git push"));
        assert_ne!(run_key("/p/app", "npm run dev"), run_key("/p/web", "npm run dev"));
        assert_ne!(run_key("/p/app", "npm run dev"), run_key("/p/app", "npm run build"));
    }

}
