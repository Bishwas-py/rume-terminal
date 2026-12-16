use std::fs;
use std::path::Path;
use tempfile::TempDir;

pub(crate) fn dir_with(files: &[(&str, &str)]) -> TempDir {
    let d = tempfile::tempdir().unwrap();
    for (f, body) in files {
        fs::write(d.path().join(f), body).unwrap();
    }
    d
}

pub(crate) fn project(at: &Path) {
    fs::create_dir_all(at.join(".git")).unwrap();
}

pub(crate) fn git_at(dir: &Path, args: &[&str]) {
    let out = crate::os::command("git").args(args).current_dir(dir).output().unwrap();
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
}

#[test]
fn a_test_folder_holds_its_files_and_git_runs_inside_it() {
    let d = dir_with(&[("a.txt", "one")]);
    assert_eq!(fs::read_to_string(d.path().join("a.txt")).unwrap(), "one");
    git_at(d.path(), &["init", "-q"]);
    assert!(d.path().join(".git").is_dir());
}
