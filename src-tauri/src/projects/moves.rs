use crate::os::{self, Slash};
use crate::paths::subdirs;
use crate::projects::about::abouts_path;
use crate::projects::detect::is_project;
use crate::projects::identity::project_id;
use crate::projects::statements::{read_said, said_path};
use crate::state::App;
use crate::storage::activity::{activity_path, relink_lines};
use crate::storage::app_files::rename_key;
use crate::storage::saved::{read_saved, write_saved, Saved};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use tauri::AppHandle;

pub(crate) fn relink(app: &AppHandle, st: &App, saved: &mut Saved, old: &str, new: &str) {
    for p in saved.folders.iter_mut().chain(saved.roots.iter_mut()).filter(|p| *p == old) {
        *p = new.to_string();
    }
    rename_key(&mut saved.ids, old, new);
    for e in saved.log.iter_mut().filter(|e| e.folder == old) {
        e.folder = new.to_string();
    }
    for e in st.events.lock().unwrap().iter_mut().filter(|e| e.folder == old) {
        e.folder = new.to_string();
    }
    if let Ok(text) = std::fs::read_to_string(activity_path(app)) {
        let _ = std::fs::write(activity_path(app), relink_lines(&text, old, new));
    }
    let mut said = read_said(app);
    rename_key(&mut said, old, new);
    let _ = std::fs::write(said_path(app), serde_json::to_string(&said).unwrap_or_default());
    let mut abouts: HashMap<String, String> = std::fs::read_to_string(abouts_path(app)).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
    rename_key(&mut abouts, old, new);
    let _ = std::fs::write(abouts_path(app), serde_json::to_string(&abouts).unwrap_or_default());
}

static INODES: std::sync::LazyLock<Mutex<HashMap<String, file_id::FileId>>> = std::sync::LazyLock::new(Default::default);

fn folder_moves(paths: &[String]) -> Vec<(String, Option<String>)> {
    let mut known = INODES.lock().unwrap();
    let mut moves = Vec::new();
    for p in paths {
        if let Some(id) = os::file_key(Path::new(p)) {
            known.insert(p.clone(), id);
            continue;
        }
        let Some(ino) = known.remove(p) else { continue };
        let renamed = Path::new(p).parent().and_then(|dir| std::fs::read_dir(dir).ok()).and_then(|entries| {
            entries.flatten().map(|e| e.path()).find(|e| e.is_dir() && os::file_key(e) == Some(ino))
        });
        let renamed = renamed.map(|r| r.slash());
        if let Some(r) = &renamed {
            known.insert(r.clone(), ino);
        }
        moves.push((p.clone(), renamed));
    }
    moves
}

#[tauri::command]
pub(crate) fn follow_folders(app: AppHandle, paths: Vec<String>) -> Result<Vec<(String, Option<String>)>, String> {
    let moves = folder_moves(&paths);
    if !moves.is_empty() {
        let mut s = read_saved(&app);
        for (old, new) in &moves {
            match (s.folders.iter().position(|p| p == old), new) {
                (Some(i), Some(n)) => s.folders[i] = n.clone(),
                (Some(i), None) => { s.folders.remove(i); }
                _ => {}
            }
        }
        write_saved(&app, &s)?;
    }
    Ok(moves)
}

const SKIP_WALK: &[&str] = &["Library", "AppData", "node_modules", "target", "Applications", "vendor", "dist", "build", "Pictures", "Music", "Movies"];

// ponytail: walks four levels under home for a folder of the same name; a deeper reorganization falls back to "find it".
pub fn find_moved(old: &Path, id: Option<&str>, home: &Path, taken: &[String]) -> Option<PathBuf> {
    if !old.starts_with(home) {
        return None;
    }
    let name = old.file_name()?;
    let mut hits = Vec::new();
    let mut stack = vec![(home.to_path_buf(), 0)];
    while let Some((dir, depth)) = stack.pop() {
        for p in subdirs(&dir) {
            let n = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
            if SKIP_WALK.contains(&n) {
                continue;
            }
            if p.file_name() == Some(name) && p != old && is_project(&p) && !taken.iter().any(|t| Path::new(t) == p) &&id.is_none_or(|want| project_id(&p).as_deref() == Some(want)) {
                hits.push(p.clone());
            } else if depth < 3 && !is_project(&p) {
                stack.push((p, depth + 1));
            }
        }
    }
    (hits.len() == 1).then(|| hits.remove(0))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_folders::dir_with;
    use std::fs;

    #[test]
    fn moved_project_is_found_by_name_and_confirmed_by_id() {
        let home = dir_with("moved-home", &[]);
        let mk = |rel: &str, pkg: &str| {
            let p = home.join(rel);
            fs::create_dir_all(&p).unwrap();
            fs::write(p.join("package.json"), format!(r#"{{"name":"{pkg}"}}"#)).unwrap();
            p
        };
        let new = mk("Projects/games/orbit-game", "orbit");
        mk("Projects/orbit-game copy", "orbit");
        mk("node_modules/orbit-game", "orbit");
        let old = home.join("Desktop/orbit-game");
        assert_eq!(find_moved(&old, Some("package.json:orbit"), &home, &[]), Some(new.clone()));
        assert_eq!(find_moved(&old, None, &home, &[]), Some(new.clone()));
        assert_eq!(find_moved(&old, Some("package.json:other"), &home, &[]), None);
        assert_eq!(find_moved(&old, None, &home, &[new.to_string_lossy().into_owned()]), None, "already pinned elsewhere");
        assert_eq!(find_moved(Path::new("/Volumes/Gone/orbit-game"), None, &home, &[]), None, "a pin off home stays put");
        mk("Pictures/orbit-game", "orbit");
        assert_eq!(find_moved(&old, None, &home, &[]), Some(new.clone()), "media folders are never walked");
        mk("Archive/orbit-game", "orbit");
        assert_eq!(find_moved(&old, Some("package.json:orbit"), &home, &[]), None);
    }

    #[test]
    fn folders_that_move_or_vanish_are_noticed() {
        let d = std::env::temp_dir().join(format!("rume-moves-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        for n in ["a", "b", "c"] {
            std::fs::create_dir_all(d.join(n)).unwrap();
        }
        let s = |n: &str| d.join(n).slash();
        let all = vec![s("a"), s("b"), s("c")];
        assert!(folder_moves(&all).is_empty());
        std::fs::rename(d.join("a"), d.join("a2")).unwrap();
        std::fs::remove_dir_all(d.join("b")).unwrap();
        let mut moves = folder_moves(&all);
        moves.sort();
        assert_eq!(moves, vec![(s("a"), Some(s("a2"))), (s("b"), None)]);
        let _ = std::fs::remove_dir_all(&d);
    }

}
