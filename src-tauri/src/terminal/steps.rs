use serde::Serialize;

const MARK: &str = "\u{1e}\n";
const PRINT_MARK: &str = " && printf '\\036\\n' && ";

#[derive(Serialize, Debug, PartialEq)]
pub(crate) struct Step {
    pub(crate) cmd: String,
    pub(crate) output: String,
}

pub fn steps_of(cmd: &str) -> Vec<&str> {
    let b = cmd.as_bytes();
    let (mut cuts, mut start, mut depth, mut quote) = (Vec::new(), 0, 0i32, None::<u8>);
    let mut i = 0;
    while i < b.len() {
        let (c, next) = (b[i], b.get(i + 1).copied());
        match quote {
            Some(q) if c == b'\\' && q != b'\'' => i += 1,
            Some(q) if c == q => quote = None,
            Some(_) => {}
            None => match c {
                b'\\' => i += 1,
                b'\'' | b'"' | b'`' => quote = Some(c),
                b'(' | b'{' => depth += 1,
                b')' | b'}' if depth == 0 => return vec![cmd],
                b')' | b'}' => depth -= 1,
                b'#' if i == 0 || b[i - 1].is_ascii_whitespace() => return vec![cmd],
                b'<' | b'[' if next == Some(c) => return vec![cmd],
                b'&' if depth == 0 && next == Some(b'&') => {
                    cuts.push(&cmd[start..i]);
                    i += 1;
                    start = i + 1;
                }
                _ => {}
            },
        }
        i += 1;
    }
    cuts.push(&cmd[start..]);
    let steps: Vec<&str> = cuts.into_iter().map(str::trim).collect();
    if quote.is_some() || depth != 0 || steps.iter().any(|s| s.is_empty()) { vec![cmd] } else { steps }
}

pub fn marked(steps: &[&str]) -> String {
    steps.join(PRINT_MARK)
}

pub fn unmarked(text: &str) -> String {
    text.replace(MARK, "")
}

pub(crate) fn step_outputs(steps: &[&str], log: &str, last: impl Fn(&str) -> String) -> Vec<Step> {
    if steps.len() < 2 {
        return Vec::new();
    }
    log.split(MARK).zip(steps).map(|(out, cmd)| Step { cmd: cmd.to_string(), output: last(out) }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_chained_command_splits_at_its_top_level_ands() {
        assert_eq!(steps_of("git add -A && git commit -m 'a && b' && git push"), ["git add -A", "git commit -m 'a && b'", "git push"]);
        assert_eq!(steps_of("cd alpha &&\n  make"), ["cd alpha", "make"]);
        assert_eq!(steps_of("a | b && c || d"), ["a | b", "c || d"]);
        assert_eq!(steps_of("(cd x && make) && ls"), ["(cd x && make)", "ls"]);
        assert_eq!(steps_of("echo $(a && b) && c"), ["echo $(a && b)", "c"]);
        assert_eq!(steps_of("echo \"x && y\" && echo `a && b`"), ["echo \"x && y\"", "echo `a && b`"]);
        assert_eq!(steps_of("sleep 1 & wait && ls"), ["sleep 1 & wait", "ls"]);
    }

    #[test]
    fn anything_the_splitter_cannot_read_stays_one_step() {
        for cmd in ["ls", "echo a # && b", "cat <<EOF && x", "a && ", "echo 'open && b", "echo ) && b", "a \\&& b", "[[ -f a && -d b ]] && ls"] {
            assert_eq!(steps_of(cmd), [cmd], "{cmd}");
        }
    }

    #[test]
    fn steps_print_a_mark_between_them_and_the_mark_is_never_shown() {
        let cmd = marked(&["a", "b", "c"]);
        assert_eq!(cmd, "a && printf '\\036\\n' && b && printf '\\036\\n' && c");
        assert_eq!(marked(&["ls"]), "ls");
        assert_eq!(unmarked("one\n\u{1e}\ntwo\u{1e}\nthree"), "one\ntwothree");
    }

    #[cfg(unix)]
    #[test]
    fn a_marked_command_prints_and_exits_as_the_plain_one_does() {
        let sh = |cmd: &str| std::process::Command::new("sh").args(["-c", cmd]).output().unwrap();
        for cmd in ["echo one && printf two && echo three", "echo one && false && echo three", "cd / && pwd && ls -d tmp"] {
            let (plain, mine) = (sh(cmd), sh(&marked(&steps_of(cmd))));
            assert_eq!(plain.status.code(), mine.status.code(), "{cmd}");
            assert_eq!(String::from_utf8_lossy(&plain.stdout), unmarked(&String::from_utf8_lossy(&mine.stdout)), "{cmd}");
        }
    }

    #[test]
    fn each_step_gets_the_output_it_printed() {
        let last = |s: &str| s.trim_end().to_string();
        let log = "one\n\u{1e}\n\u{1e}\nthree\n";
        assert_eq!(step_outputs(&["a", "b", "c"], log, last), [
            Step { cmd: "a".into(), output: "one".into() },
            Step { cmd: "b".into(), output: String::new() },
            Step { cmd: "c".into(), output: "three".into() },
        ]);
        assert_eq!(step_outputs(&["a", "b", "c"], "failed here\n", last), [Step { cmd: "a".into(), output: "failed here".into() }]);
        assert!(step_outputs(&["a"], "one\n", last).is_empty());
    }
}
