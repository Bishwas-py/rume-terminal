use crate::os::Slash;
use crate::paths::{mtime, subdirs};
use crate::projects::icons::icon_of;
use crate::state::App;
use crate::storage::activity::Event;
use crate::system::process::off_main;
use serde::Serialize;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use tauri::State;

#[tauri::command]
pub(crate) async fn projects(st: State<'_, App>, roots: Vec<String>, known: Vec<String>) -> Result<Vec<Project>, ()> {
    let last = latest_per_folder(st.prompts.lock().unwrap().iter().map(|p| (p.folder.clone(), p.at)).chain(st.events.lock().unwrap().iter().map(|e| (e.folder.clone(), e.at))));
    off_main(move || {
        let roots: Vec<&Path> = roots.iter().map(Path::new).collect();
        let mut out = all_projects(&roots, &known);
        for c in &mut out {
            c.at = c.at.max(last.get(&c.path).copied().unwrap_or(0));
        }
        out.sort_by(|a, b| b.at.cmp(&a.at));
        out
    })
    .await
    .map_err(|_| ())
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Project {
    pub path: String,
    pub name: String,
    pub at: u64,
    pub icon: Option<String>,
}

const MARKERS: &[&str] = &[
    ".git", "package.json", "Cargo.toml", "pyproject.toml", "go.mod", "project.godot", "Package.swift", "composer.json",
    "Gemfile", "pom.xml", "requirements.txt", "manifest.json",
];

pub fn is_project(dir: &Path) -> bool {
    MARKERS.iter().any(|m| dir.join(m).exists())
}

const USUAL_ROOTS: &[&str] = &[
    "Projects", "projects", "Developer", "developer", "dev", "Dev", "code", "Code", "src", "repos", "Repos", "git", "GitHub",
    "workspace", "Workspace", "work", "Work", "Sites", "Documents/GitHub", "Documents/Projects", "Documents/Code", "go/src", "source/repos",
];

pub fn common_roots(home: &Path) -> Vec<PathBuf> {
    let mut seen = std::collections::HashSet::new();
    USUAL_ROOTS.iter().map(|n| home.join(n)).filter(|p| is_root(p, home))
        .filter(|p| crate::os::file_key(p).is_some_and(|id| seen.insert(id))).collect()
}

pub fn all_projects(roots: &[&Path], known: &[String]) -> Vec<Project> {
    let mut seen = std::collections::HashSet::new();
    let child = |p: PathBuf| Project {
        name: p.file_name().unwrap_or_default().to_string_lossy().into(),
        icon: icon_of(&p),
        at: mtime(&p),
        path: p.slash(),
    };
    let found = roots.iter().flat_map(|r| subdirs(r).filter(|p| is_project(p)));
    let known = known.iter().map(PathBuf::from).filter(|p| p.is_dir());
    found.chain(known).filter(|p| seen.insert(p.clone())).map(child).collect()
}

pub(crate) fn latest_per_folder<K: std::hash::Hash + Eq>(worked: impl IntoIterator<Item = (K, u64)>) -> HashMap<K, u64> {
    let mut latest: HashMap<K, u64> = HashMap::new();
    for (folder, at) in worked {
        let last = latest.entry(folder).or_default();
        *last = (*last).max(at);
    }
    latest
}

pub fn first_folders(events: &[Event], chats: &[(String, u64)], home: &Path, limit: usize) -> Vec<String> {
    let worked = events.iter().map(|e| (e.folder.as_str(), e.at)).chain(chats.iter().map(|(f, at)| (f.as_str(), *at)));
    let mut found: Vec<(&str, u64)> = latest_per_folder(worked.filter(|(f, _)| !f.is_empty())).into_iter()
        .filter(|(f, _)| { let p = Path::new(f); p != home && p.is_dir() && is_project(p) && !is_root(p, home) })
        .collect();
    found.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
    found.into_iter().take(limit).map(|(f, _)| f.to_string()).collect()
}

pub fn project_count(dir: &Path) -> usize {
    subdirs(dir).filter(|p| is_project(p)).count()
}

pub fn is_root(dir: &Path, home: &Path) -> bool {
    dir == home || (!is_project(dir) && subdirs(dir).filter(|p| is_project(p)).take(3).count() >= 3)
}

pub fn shared_parents<S: AsRef<str>>(paths: &[S]) -> Vec<String> {
    let mut count: Vec<(String, usize)> = Vec::new();
    for p in paths {
        let Some(parent) = Path::new(p.as_ref()).parent() else { continue };
        let parent = parent.slash();
        match count.iter_mut().find(|(f, _)| *f == parent) {
            Some(c) => c.1 += 1,
            None => count.push((parent, 1)),
        }
    }
    count.retain(|(_, n)| *n >= 2);
    count.sort_by(|a, b| b.1.cmp(&a.1));
    count.into_iter().map(|(f, _)| f).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_folders::project;
    use std::fs;

    #[test]
    fn each_folder_keeps_its_latest_time() {
        let got = latest_per_folder([("/a", 5), ("/b", 2), ("/a", 9), ("/a", 1)]);
        assert_eq!(got, HashMap::from([("/a", 9), ("/b", 2)]));
    }

    #[test]
    fn shared_parents_of_recent_projects_are_root_candidates() {
        let recent = ["/u/code/a", "/u/work/x", "/u/code/b", "/u/code/c", "/u/work/y", "/u/notes"];
        assert_eq!(shared_parents(&recent), ["/u/code", "/u/work"].map(crate::os::slash));
        assert!(shared_parents(&["/u/one/a", "/u/two/b"]).is_empty());
    }

    #[test]
    fn first_folders_are_the_latest_projects_from_shell_history() {
        let d = tempfile::tempdir().unwrap();
        let h = d.path();
        let (a, b, c, loose) = (h.join("Desktop/a"), h.join("Desktop/b"), h.join("Downloads/c-main"), h.join("Desktop/loose"));
        for p in [&a, &b, &c] { project(p); }
        fs::create_dir_all(&loose).unwrap();
        let ev = |at: u64, f: &Path| Event { at, folder: f.to_string_lossy().into(), cmd: Some("ls".into()) };
        let events = vec![ev(1, &a), ev(5, &b), ev(9, &loose), ev(7, &h.join("Desktop")), ev(3, &c), ev(8, h), ev(6, &a)];
        let s = |p: &Path| p.to_string_lossy().into_owned();
        assert_eq!(first_folders(&events, &[], h, 3), vec![s(&a), s(&b), s(&c)]);
        assert_eq!(first_folders(&events, &[], h, 1), vec![s(&a)]);
        assert!(first_folders(&[], &[], h, 3).is_empty());
    }

    #[test]
    fn first_folders_come_from_agent_chats_when_the_shell_history_has_no_cd() {
        let d = tempfile::tempdir().unwrap();
        let h = d.path();
        let (a, b) = (h.join("code/a"), h.join("Downloads/b"));
        for p in [&a, &b] { project(p); }
        let s = |p: &Path| p.to_string_lossy().into_owned();
        let chats = vec![(s(&a), 2), (s(&b), 9), (s(h), 5)];
        assert_eq!(first_folders(&[], &chats, h, 3), vec![s(&b), s(&a)]);
    }

    #[test]
    fn root_is_a_folder_of_projects_that_is_not_one_itself() {
        let d = tempfile::tempdir().unwrap();
        let home = Path::new("/nowhere");
        for n in ["a", "b"] {
            project(&d.path().join(n));
        }
        assert!(!is_root(d.path(), home));
        project(&d.path().join("c"));
        assert!(is_root(d.path(), home));
        fs::write(d.path().join("package.json"), b"{}").unwrap();
        assert!(!is_root(d.path(), home));
        assert!(is_root(home, home));
    }

    #[test]
    fn projects_come_from_every_root_and_known_folders_once() {
        let d = tempfile::tempdir().unwrap();
        let (a, b) = (d.path().join("work"), d.path().join("Documents/GitHub"));
        for p in ["one", "two", "three"] { project(&a.join(p)); }
        project(&b.join("four"));
        fs::create_dir_all(a.join("notes")).unwrap();
        let x = d.path().join("Downloads");
        fs::create_dir_all(&x).unwrap();
        let known = [a.join("one"), x.clone(), d.path().join("gone")].map(|p| p.to_string_lossy().into_owned());
        let mut names: Vec<String> = all_projects(&[a.as_path(), b.as_path()], &known).into_iter().map(|c| c.name).collect();
        names.sort();
        assert_eq!(names, ["Downloads", "four", "one", "three", "two"]);
    }

    #[test]
    fn usual_project_folders_are_found_wherever_people_keep_them() {
        let d = tempfile::tempdir().unwrap();
        for p in ["a", "b", "c"] { project(&d.path().join("code").join(p)); project(&d.path().join("Documents/GitHub").join(p)); }
        project(&d.path().join("Developer/solo"));
        let found = common_roots(d.path());
        let rel: Vec<String> = found.iter().map(|p| p.strip_prefix(d.path()).unwrap().to_string_lossy().into_owned()).collect();
        assert_eq!(rel, ["code", "Documents/GitHub"]);
    }

}
