pub fn bare_command(reply: &str) -> String {
    reply.lines().filter(|l| !l.trim_start().starts_with("```"))
        .map(|l| l.trim().strip_prefix("$ ").unwrap_or(l.trim()))
        .collect::<Vec<_>>().join("\n").trim().to_string()
}

pub(crate) fn shell_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shell_args_stay_bare_when_safe_and_are_single_quoted_otherwise() {
        assert_eq!(shell_quote("it's"), r"'it'\''s'");
        assert_eq!(crate::os::sh_arg("feature/login-2"), "feature/login-2");
        assert_eq!(crate::os::sh_arg(""), "''");
        assert_eq!(crate::os::sh_arg("a b"), "'a b'");
        assert_eq!(crate::os::sh_arg("it's"), shell_quote("it's"));
    }

    #[test]
    fn harness_replies_become_one_bare_command() {
        assert_eq!(bare_command("git push"), "git push");
        assert_eq!(bare_command("```zsh\n$ git push origin main\n```"), "git push origin main");
        assert_eq!(bare_command("```\ncd app &&\nnpm i\n```\n"), "cd app &&\nnpm i");
        assert_eq!(bare_command("  open -a 'Some App'  "), "open -a 'Some App'");
    }

}
