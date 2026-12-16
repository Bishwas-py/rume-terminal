use crate::agents::registry;
use crate::os::{self, Shell};
use crate::paths::home;
use std::path::PathBuf;

pub(crate) fn shell() -> String {
    static SHELL: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    SHELL.get_or_init(os::shell).clone()
}

pub(crate) fn shell_name() -> String {
    Shell::label(&shell())
}

pub(crate) fn in_shell(cmd: &str) -> std::process::Command {
    let sh = shell();
    let mut c = os::command(&sh);
    c.args(Shell::of(&sh).run(cmd));
    c
}

pub(crate) fn bin_dirs() -> Vec<PathBuf> {
    let h = home();
    let mut dirs: Vec<PathBuf> = [".local/bin", ".bun/bin", ".npm-global/bin", ".cargo/bin"].iter().map(|p| h.join(p)).collect();
    dirs.extend(registry::bin_dirs(&h));
    dirs.extend(os::system_bins());
    dirs.extend(std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()));
    dirs
}

pub(crate) fn agent_command(bin: &std::path::Path, args: &[&str], dirs: &[PathBuf]) -> std::process::Command {
    let mut cmd = os::command(bin);
    cmd.args(args).env("PATH", std::env::join_paths(dirs).unwrap_or_default()).stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped());
    cmd
}

pub fn find_bin(name: &str, dirs: &[PathBuf]) -> Option<PathBuf> {
    let names = crate::os::exe_names(name);
    dirs.iter().flat_map(|d| names.iter().map(move |n| d.join(n))).find(|p| crate::os::runnable(p))
}

pub fn short_error(h: &str, stderr: &str) -> String {
    match stderr.lines().map(str::trim).find(|l| !l.is_empty()) {
        Some(l) => format!("{h} could not start: {l}").chars().take(200).collect(),
        None => format!("{h} could not start"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn an_agent_command_finds_tools_on_the_given_dirs_and_takes_its_args() {
        let dirs = [PathBuf::from("/opt/a"), PathBuf::from("/opt/b")];
        let cmd = agent_command(std::path::Path::new("/opt/a/claude"), &["-p", "--x"], &dirs);
        let args: Vec<_> = cmd.get_args().collect();
        assert_eq!(args, ["-p", "--x"]);
        let path = cmd.get_envs().find(|(k, _)| *k == "PATH").and_then(|(_, v)| v).unwrap();
        assert_eq!(std::env::split_paths(path).collect::<Vec<_>>(), dirs);
    }

    #[cfg(unix)]
    #[test]
    fn programs_are_found_in_install_folders_without_rc_files() {
        let root = std::env::temp_dir().join(format!("rume-bin-{}", std::process::id()));
        let (a, b) = (root.join("a"), root.join("b"));
        fs::create_dir_all(&a).unwrap();
        fs::create_dir_all(&b).unwrap();
        fs::write(b.join("claude"), "#!/bin/sh\n").unwrap();
        fs::write(a.join("codex"), "not runnable").unwrap();
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(b.join("claude"), fs::Permissions::from_mode(0o755)).unwrap();
        assert_eq!(find_bin("claude", &[a.clone(), b.clone()]), Some(b.join("claude")));
        assert_eq!(find_bin("codex", &[a, b]), None);
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn harness_errors_shrink_to_one_line() {
        let stack = "Error: spawn /opt/x/codex ENOENT\n    at ChildProcess._handle.onexit (node:internal)\n{ errno: -2 }";
        assert_eq!(short_error("codex", stack), "codex could not start: Error: spawn /opt/x/codex ENOENT");
        assert_eq!(short_error("claude", "  \n"), "claude could not start");
        assert!(short_error("codex", &"x".repeat(500)).chars().count() <= 200);
    }

}
