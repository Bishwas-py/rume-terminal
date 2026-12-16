use crate::paths::subdirs;
use crate::projects::detect::is_project;
use crate::projects::identity::project_id;
use std::path::{Path, PathBuf};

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

}
