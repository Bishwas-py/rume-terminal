const UNKNOWN: char = '\u{0}';

// ponytail: reads the typed line, so history recall and tab completion make it unknown; OSC 133 shell integration later.
pub fn feed_input(line: &mut String, data: &str) -> Option<String> {
    let mut done = None;
    let mut chars = data.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\r' | '\n' => {
                let l = std::mem::take(line);
                done = (!l.starts_with(UNKNOWN) && !l.trim().is_empty()).then(|| l.trim().to_string());
            }
            '\x7f' | '\x08' => {
                line.pop();
            }
            '\x03' | '\x15' => line.clear(),
            '\t' | '\x01' | '\x02' | '\x05' | '\x06' | '\x17' => line.insert(0, UNKNOWN),
            '\x1b' => {
                let mut seq = String::new();
                if chars.peek() == Some(&'[') {
                    chars.next();
                    while let Some(&n) = chars.peek() {
                        chars.next();
                        seq.push(n);
                        if n.is_ascii_alphabetic() || n == '~' {
                            break;
                        }
                    }
                }
                if seq != "200~" && seq != "201~" && !line.starts_with(UNKNOWN) {
                    line.insert(0, UNKNOWN);
                }
            }
            c if !c.is_control() => line.push(c),
            _ => {}
        }
    }
    done
}

#[cfg(test)]
mod tests {
    use super::*;


    #[test]
    fn feed_input_returns_line_on_enter_and_handles_backspace() {
        let mut l = String::new();
        assert_eq!(feed_input(&mut l, "pyth"), None);
        assert_eq!(feed_input(&mut l, "x\x7fon run.py"), None);
        assert_eq!(feed_input(&mut l, "\r"), Some("python run.py".into()));
        assert_eq!(l, "");
        assert_eq!(feed_input(&mut l, "\x1b[A\r"), None);
        assert_eq!(feed_input(&mut l, "ls\x03"), None);
        assert_eq!(feed_input(&mut l, "pwd\r"), Some("pwd".into()));
        for jump in ["\x01", "\x05", "\x1bb", "\x1b\x7f", "\x17"] {
            assert_eq!(feed_input(&mut l, &format!("ls{jump}x\r")), None, "{jump:?}");
        }
    }

}
