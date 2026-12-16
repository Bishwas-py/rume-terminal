use std::path::{Path, PathBuf};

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
