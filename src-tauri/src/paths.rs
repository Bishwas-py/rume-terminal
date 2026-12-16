use crate::clock::epoch_ms;
use crate::os::Slash;
use std::path::{Path, PathBuf};

pub(crate) fn home() -> PathBuf {
    dirs::home_dir().unwrap_or_else(|| PathBuf::from("/"))
}

pub(crate) fn or_home(folder: String) -> String {
    if folder.is_empty() { home().slash() } else { folder }
}

pub(crate) fn dir_entries(dir: &Path) -> impl Iterator<Item = std::fs::DirEntry> + use<> {
    std::fs::read_dir(dir).into_iter().flatten().flatten()
}

pub(crate) fn subdirs(dir: &Path) -> impl Iterator<Item = PathBuf> {
    dir_entries(dir).map(|e| e.path()).filter(|p| {
        p.is_dir() && !p.file_name().and_then(|n| n.to_str()).unwrap_or(".").starts_with('.')
    })
}

pub(crate) fn mtime(p: &Path) -> u64 {
    std::fs::metadata(p).and_then(|m| m.modified()).map_or(0, epoch_ms)
}

pub fn nearest_dir(p: &Path) -> PathBuf {
    p.ancestors().find(|a| a.is_dir()).unwrap_or(Path::new("/")).to_path_buf()
}

pub fn path_slug(folder: &str) -> String {
    folder.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' { c } else { '-' }).collect()
}

pub fn expand(p: &str, home: &Path) -> PathBuf {
    match p.strip_prefix('~') {
        Some("") => home.to_path_buf(),
        Some(rest) if rest.starts_with('/') => home.join(&rest[1..]),
        _ => PathBuf::from(p),
    }
}

pub fn real_links(mut seen: Vec<String>, home: &Path) -> Vec<String> {
    seen.retain(|l| l.contains("://") || expand(l, home).exists());
    seen
}

pub fn name_of(p: &str) -> String {
    Path::new(p).file_name().and_then(|n| n.to_str()).unwrap_or(p).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_folders::dir_with;
    use std::fs;

    #[test]
    fn dir_entries_lists_a_folder_and_nothing_for_a_missing_one() {
        let d = tempfile::tempdir().unwrap();
        fs::write(d.path().join("a.md"), "").unwrap();
        fs::create_dir(d.path().join("sub")).unwrap();
        let mut names: Vec<String> = dir_entries(d.path()).map(|e| e.file_name().to_string_lossy().into_owned()).collect();
        names.sort();
        assert_eq!(names, ["a.md", "sub"]);
        assert_eq!(dir_entries(&d.path().join("missing")).count(), 0);
    }

    #[test]
    fn missing_folder_opens_its_nearest_parent() {
        let d = dir_with(&[]);
        let d = d.path();
        assert_eq!(nearest_dir(&d.join("gone/deeper")), d);
        assert_eq!(nearest_dir(d), d);
    }

    #[test]
    fn a_shown_path_counts_as_a_link_only_when_the_file_is_there() {
        let home = tempfile::tempdir().unwrap();
        fs::write(home.path().join("page.html"), "x").unwrap();
        let real = home.path().join("page.html").to_string_lossy().into_owned();
        let seen: Vec<String> = ["http://127.0.0.1:4131/", "/assets/suja.jpg", "~/page.html", real.as_str(), "file:///tmp/a.html", "~/gone.png"].map(String::from).into();
        assert_eq!(real_links(seen, home.path()), ["http://127.0.0.1:4131/", "~/page.html", real.as_str(), "file:///tmp/a.html"]);
    }

    #[test]
    fn a_tilde_path_expands_to_home_and_others_stay() {
        let home = Path::new("/home/me");
        assert_eq!(expand("~/beta/a.png", home), PathBuf::from("/home/me/beta/a.png"));
        assert_eq!(expand("~", home), PathBuf::from("/home/me"));
        assert_eq!(expand("/p/a.png", home), PathBuf::from("/p/a.png"));
        assert_eq!(expand("~other/a", home), PathBuf::from("~other/a"));
    }

    #[test]
    fn claude_keeps_sessions_under_the_dashed_path() {
        assert_eq!(path_slug("/Users/a/Projects/some.site"), "-Users-a-Projects-some-site");
    }

}
