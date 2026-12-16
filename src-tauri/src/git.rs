use crate::os::{self, Slash};
use std::path::{Path, PathBuf};

#[tauri::command]
pub(crate) async fn clone_repo(text: String, root: String) -> Result<Option<String>, String> {
    let Some((url, name)) = repo_in(&text) else { return Ok(None) };
    let path = Path::new(&root).join(&name);
    if path.is_dir() {
        return Ok(Some(path.slash()));
    }
    let bin = git().ok_or_else(|| os::no_git(os::WINDOWS))?;
    let (r, n) = (root.clone(), name.clone());
    let out = tauri::async_runtime::spawn_blocking(move || {
        os::command(bin).args(["clone", &url, &n]).current_dir(&r).output()
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| e.to_string())?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        return Err(err.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("git clone failed").trim().to_string());
    }
    Ok(Some(path.slash()))
}

pub(crate) fn git() -> Option<PathBuf> {
    pick_git(&os::git_candidates(), |p| p.is_file())
}

#[tauri::command]
pub(crate) fn git_ready() -> bool {
    git().is_some()
}

#[tauri::command]
pub(crate) fn install_git() -> Result<(), String> {
    os::install_git()
}

pub(crate) fn git_in(dir: &Path) -> impl Fn(&[&str]) -> String + '_ {
    let bin = git();
    move |args: &[&str]| {
        bin.as_ref().and_then(|b| os::command(b).args(args).current_dir(dir).output().ok())
            .filter(|o| o.status.success()).map(|o| String::from_utf8_lossy(&o.stdout).trim_end().to_string()).unwrap_or_default()
    }
}

pub fn git_brief(porcelain_branch: &str) -> Option<(String, usize, usize)> {
    let mut lines = porcelain_branch.lines();
    let head = lines.next()?.strip_prefix("## ")?;
    let branch = head.split("...").next().unwrap_or(head).split(' ').next().unwrap_or("").to_string();
    let ahead = head.split("[ahead ").nth(1).and_then(|s| s.split([']', ',']).next()?.trim().parse().ok()).unwrap_or(0);
    Some((branch, lines.filter(|l| !l.trim().is_empty()).count(), ahead))
}

pub fn pick_git(candidates: &[PathBuf], exists: impl Fn(&Path) -> bool) -> Option<PathBuf> {
    candidates.iter().find(|p| exists(p)).cloned()
}

pub fn repo_in(text: &str) -> Option<(String, String)> {
    const HOSTS: [&str; 3] = ["github.com", "gitlab.com", "bitbucket.org"];
    text.split_whitespace().find_map(|w| {
        let url = w.trim_end_matches(['/', '.', ',', ')']);
        let ssh = url.starts_with("git@");
        let rest = if ssh { url.split_once(':')?.1 } else { url.strip_prefix("https://").or_else(|| url.strip_prefix("http://"))? };
        if !ssh && !HOSTS.iter().any(|h| rest.starts_with(h)) {
            return None;
        }
        let parts: Vec<&str> = rest.split('/').filter(|p| !p.is_empty()).collect();
        if parts.len() < if ssh { 2 } else { 3 } {
            return None;
        }
        let name = parts.last()?.trim_end_matches(".git");
        (!name.is_empty()).then(|| (url.to_string(), name.to_string()))
    })
}

#[cfg(test)]
mod tests {
    use super::*;


    #[test]
    fn git_brief_reads_branch_dirty_and_ahead() {
        assert_eq!(git_brief("## feat/x...origin/feat/x [ahead 2]\n M a.rs\n?? b.rs\n"), Some(("feat/x".into(), 2, 2)));
        assert_eq!(git_brief("## main\n"), Some(("main".into(), 0, 0)));
        assert_eq!(git_brief(""), None);
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn real_git_only_never_the_stub() {
        let has = |list: &'static [&'static str]| move |p: &Path| list.iter().any(|x| Path::new(x) == p);
        let pick = |list| pick_git(&crate::os::git_candidates(), has(list));
        assert_eq!(pick(&["/usr/bin/git"]), None);
        assert_eq!(pick(&["/usr/bin/git", "/Library/Developer/CommandLineTools/usr/bin/git"]), Some(PathBuf::from("/Library/Developer/CommandLineTools/usr/bin/git")));
        assert_eq!(pick(&["/opt/homebrew/bin/git", "/Library/Developer/CommandLineTools/usr/bin/git"]), Some(PathBuf::from("/opt/homebrew/bin/git")));
        assert_eq!(pick(&["/Applications/Xcode.app/Contents/Developer/usr/bin/git"]), Some(PathBuf::from("/Applications/Xcode.app/Contents/Developer/usr/bin/git")));
    }

    #[test]
    fn repo_urls_name_their_folder() {
        assert_eq!(repo_in("clone a folder for https://github.com/someone/some-repo please"), Some(("https://github.com/someone/some-repo".into(), "some-repo".into())));
        assert_eq!(repo_in("git@github.com:a/b.git"), Some(("git@github.com:a/b.git".into(), "b".into())));
        assert_eq!(repo_in("https://gitlab.com/g/sub/proj.git/"), Some(("https://gitlab.com/g/sub/proj.git".into(), "proj".into())));
        assert_eq!(repo_in("make me a todo app"), None);
        assert_eq!(repo_in("see https://example.com/docs"), None);
    }

}
