use crate::os;
use std::collections::HashMap;

pub(crate) fn alive(pid: u32) -> bool {
    std::process::Command::new("kill").args(["-0", &pid.to_string()]).status().is_ok_and(|s| s.success())
}

pub(crate) fn stdout(args: &[&str]) -> String {
    os::command(args[0]).args(&args[1..]).output().map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default()
}

#[derive(Debug, Clone, PartialEq)]
pub struct Proc {
    pub pid: u32,
    pub ppid: u32,
    pub tpgid: u32,
    pub secs: u64,
    pub cmd: String,
}

fn etime_secs(s: &str) -> Option<u64> {
    let (days, rest) = s.split_once('-').map_or(Ok((0, s)), |(d, r)| d.parse::<u64>().map(|d| (d, r))).ok()?;
    let mut secs = 0;
    for part in rest.split(':') {
        secs = secs * 60 + part.parse::<u64>().ok()?;
    }
    Some(days * 86400 + secs)
}

pub fn parse_ps(text: &str) -> Vec<Proc> {
    text.lines()
        .filter_map(|l| {
            let mut it = l.split_whitespace();
            let (pid, ppid, tpgid, secs) = (it.next()?.parse().ok()?, it.next()?.parse().ok()?, it.next()?.parse::<i64>().ok()?.max(0) as u32, etime_secs(it.next()?)?);
            let cmd = it.collect::<Vec<_>>().join(" ");
            (!cmd.is_empty()).then_some(Proc { pid, ppid, tpgid, secs, cmd })
        })
        .collect()
}

pub fn lsof_records(text: &str) -> Vec<(u32, Vec<(char, &str)>)> {
    let mut out: Vec<(u32, Vec<(char, &str)>)> = Vec::new();
    for l in text.lines() {
        let Some(tag) = l.chars().next() else { continue };
        let v = &l[1..];
        if tag == 'p' {
            if let Ok(pid) = v.parse() {
                out.push((pid, Vec::new()));
            }
        } else if let Some(last) = out.last_mut() {
            last.1.push((tag, v));
        }
    }
    out
}

pub fn parse_lsof_files(text: &str) -> HashMap<u32, String> {
    lsof_records(text)
        .into_iter()
        .filter_map(|(pid, f)| {
            let reg = f.iter().any(|&(t, v)| t == 't' && v == "REG");
            let name = f.iter().find(|&&(t, _)| t == 'n').map(|&(_, v)| v.to_string());
            if reg { name.map(|n| (pid, n)) } else { None }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;


    #[test]
    fn ps_lines_parse_with_elapsed_time() {
        let ps = "  101     1   102     05:12 /bin/zsh -l\n  102   101   102 1-02:03:04 claude --x\n  bad line\n";
        assert_eq!(parse_ps(ps), vec![
            Proc { pid: 101, ppid: 1, tpgid: 102, secs: 312, cmd: "/bin/zsh -l".into() },
            Proc { pid: 102, ppid: 101, tpgid: 102, secs: 93784, cmd: "claude --x".into() },
        ]);
    }

    #[test]
    fn lsof_gives_file_stdout_and_listening_ports() {
        let files = "p10\nf1\ntREG\nn/tmp/t/a.output\np11\nf1\ntPIPE\nn->0x1\n";
        assert_eq!(parse_lsof_files(files), HashMap::from([(10, "/tmp/t/a.output".to_string())]));
    }

}
