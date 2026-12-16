use crate::clock::ago;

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

#[cfg(test)]
mod tests {
    use super::*;


    #[test]
    fn fact_line_joins_what_is_known() {
        let now = 10 * 3_600_000;
        assert_eq!(fact_line(Some(("feat/x".into(), 3, 0)), Some(("bun dev", now - 2 * 3_600_000)), now), "3 uncommitted · ran bun dev 2h ago · feat/x");
        assert_eq!(fact_line(Some(("main".into(), 0, 1)), None, now), "clean · 1 unpushed · main");
        assert_eq!(fact_line(None, Some(("ls", now - 30_000)), now), "ran ls just now");
        assert_eq!(fact_line(None, None, now), "");
    }

}
