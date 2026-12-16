use crate::os;
use std::collections::HashMap;

pub(crate) fn alive(pid: u32) -> bool {
    std::process::Command::new("kill").args(["-0", &pid.to_string()]).status().is_ok_and(|s| s.success())
}

pub(crate) async fn off_main<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(f).await.map_err(|e| e.to_string())
}

pub(crate) fn stdout_or_stderr(out: std::process::Output) -> Result<String, String> {
    if out.status.success() { Ok(String::from_utf8_lossy(&out.stdout).into_owned()) } else { Err(String::from_utf8_lossy(&out.stderr).into_owned()) }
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

pub(crate) fn children(procs: &[Proc]) -> HashMap<u32, Vec<&Proc>> {
    let mut kids: HashMap<u32, Vec<&Proc>> = HashMap::new();
    for p in procs.iter().filter(|p| p.pid != p.ppid) {
        kids.entry(p.ppid).or_default().push(p);
    }
    kids
}

pub(crate) fn descendants(kids: &HashMap<u32, Vec<&Proc>>, roots: &[u32]) -> Vec<u32> {
    let (mut out, mut stack) = (Vec::new(), roots.to_vec());
    while let Some(p) = stack.pop() {
        for c in kids.get(&p).into_iter().flatten() {
            out.push(c.pid);
            stack.push(c.pid);
        }
    }
    out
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
    fn elapsed_time_reads_seconds_minutes_hours_and_days() {
        assert_eq!(etime_secs("07"), Some(7));
        assert_eq!(etime_secs("05:12"), Some(312));
        assert_eq!(etime_secs("02:03:04"), Some(7384));
        assert_eq!(etime_secs("1-02:03:04"), Some(86400 + 7384));
        assert_eq!(etime_secs("x:10"), None);
        assert_eq!(etime_secs("a-01:00"), None);
    }

    #[test]
    fn off_main_hands_back_the_closure_result_or_its_panic_as_text() {
        assert_eq!(tauri::async_runtime::block_on(off_main(|| 2 + 2)), Ok(4));
        assert!(tauri::async_runtime::block_on(off_main(|| -> u8 { panic!("boom") })).is_err());
    }

    #[cfg(unix)]
    #[test]
    fn a_finished_command_gives_its_output_or_its_error_text() {
        let run = |script: &str| std::process::Command::new("sh").args(["-c", script]).output().unwrap();
        assert_eq!(stdout_or_stderr(run("echo out; echo err >&2")), Ok("out\n".to_string()));
        assert_eq!(stdout_or_stderr(run("echo out; echo err >&2; exit 3")), Err("err\n".to_string()));
    }

    fn proc(pid: u32, ppid: u32) -> Proc {
        Proc { pid, ppid, tpgid: 0, secs: 1, cmd: format!("p{pid}") }
    }

    #[test]
    fn descendants_reach_every_level_below_the_roots_and_nothing_else() {
        let procs = [proc(0, 0), proc(1, 0), proc(10, 1), proc(11, 10), proc(12, 11), proc(20, 1), proc(30, 99)];
        let kids = children(&procs);
        let mut under = descendants(&kids, &[10]);
        under.sort();
        assert_eq!(under, [11, 12]);
        let mut both = descendants(&kids, &[10, 20]);
        both.sort();
        assert_eq!(both, [11, 12]);
        assert!(descendants(&kids, &[12]).is_empty());
        let mut all = descendants(&kids, &[0]);
        all.sort();
        assert_eq!(all, [1, 10, 11, 12, 20], "a process listed as its own parent is not walked again");
    }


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
