pub fn bare_command(reply: &str) -> String {
    reply.lines().filter(|l| !l.trim_start().starts_with("```"))
        .map(|l| l.trim().strip_prefix("$ ").unwrap_or(l.trim()))
        .collect::<Vec<_>>().join("\n").trim().to_string()
}

fn shell_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

#[cfg(test)]
mod tests {
    use super::*;


    #[test]
    fn harness_replies_become_one_bare_command() {
        assert_eq!(bare_command("git push"), "git push");
        assert_eq!(bare_command("```zsh\n$ git push origin main\n```"), "git push origin main");
        assert_eq!(bare_command("```\ncd app &&\nnpm i\n```\n"), "cd app &&\nnpm i");
        assert_eq!(bare_command("  open -a 'Some App'  "), "open -a 'Some App'");
    }

}
