use crate::files::IGNORED_DIRS;
use crate::os::Slash;
use crate::paths::subdirs;
use crate::projects::detect::is_project;
use std::path::{Path, PathBuf};

const ICONS: &[&str] = &[
    "icon.png", "src-tauri/icons/icon.png", "icons/icon.png", "icons/icon-128.png", "store/icon.png",
    "static/favicon.png", "public/favicon.png", "favicon.png", "static/favicon.svg", "public/favicon.svg", "app/icon.png",
    "logo.png", "static/logo.png", "public/logo.png", "assets/logo.png", "logo.svg",
];

fn icon_here(dir: &Path) -> Option<PathBuf> {
    if let Some(p) = ICONS.iter().map(|c| dir.join(c)).find(|p| p.is_file()) {
        return Some(p);
    }
    std::fs::read_dir(dir.join("Assets.xcassets/AppIcon.appiconset"))
        .ok()?
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "png"))
        .max_by_key(|p| std::fs::metadata(p).map(|m| m.len()).unwrap_or(0))
}

pub(crate) fn icon_of(dir: &Path) -> Option<String> {
    find_icon(dir).map(|p| p.slash())
}

pub fn find_icon(dir: &Path) -> Option<PathBuf> {
    let mut level = vec![dir.to_path_buf()];
    for _ in 0..if is_project(dir) { 3 } else { 1 } {
        let mut found: Vec<PathBuf> = level.iter().filter_map(|d| icon_here(d)).collect();
        if !found.is_empty() {
            found.sort();
            return found.into_iter().next();
        }
        level = level
            .iter()
            .flat_map(|d| subdirs(d))
            .filter(|p| !IGNORED_DIRS.contains(&p.file_name().and_then(|n| n.to_str()).unwrap_or("")))
            .take(300)
            .collect();
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_folders::project;
    use std::fs;

    #[test]
    fn icon_of_gives_the_icon_path_with_forward_slashes() {
        let d = tempfile::tempdir().unwrap();
        fs::write(d.path().join("icon.png"), "png").unwrap();
        assert_eq!(icon_of(d.path()), find_icon(d.path()).map(|p| crate::os::slash(&p.to_string_lossy())));
        assert!(icon_of(d.path()).is_some_and(|i| i.ends_with("/icon.png") && !i.contains('\\')));
        assert_eq!(icon_of(&d.path().join("missing")), None);
    }

    #[test]
    fn icon_prefers_app_icon_then_favicon_then_logo() {
        let d = tempfile::tempdir().unwrap();
        assert_eq!(find_icon(d.path()), None);
        fs::create_dir_all(d.path().join("static")).unwrap();
        fs::write(d.path().join("static/logo.png"), b"x").unwrap();
        assert_eq!(find_icon(d.path()), Some(d.path().join("static/logo.png")));
        fs::write(d.path().join("static/favicon.png"), b"x").unwrap();
        assert_eq!(find_icon(d.path()), Some(d.path().join("static/favicon.png")));
        fs::write(d.path().join("icon.png"), b"x").unwrap();
        assert_eq!(find_icon(d.path()), Some(d.path().join("icon.png")));
    }

    #[test]
    fn icon_found_in_xcode_asset_catalogs_and_monorepo_apps() {
        let d = tempfile::tempdir().unwrap();
        let set = d.path().join("PadApp/Assets.xcassets/AppIcon.appiconset");
        fs::create_dir_all(&set).unwrap();
        fs::write(set.join("icon_16.png"), b"x").unwrap();
        assert_eq!(find_icon(d.path()), None, "a plain folder is not searched deep");
        project(d.path());
        fs::create_dir_all(&set).unwrap();
        fs::write(set.join("icon_16.png"), b"x").unwrap();
        fs::write(set.join("icon_512.png"), b"xxxxxxxx").unwrap();
        fs::write(set.join("Contents.json"), b"{}").unwrap();
        assert_eq!(find_icon(d.path()), Some(set.join("icon_512.png")));

        let m = tempfile::tempdir().unwrap();
        fs::write(m.path().join("package.json"), b"{}").unwrap();
        fs::create_dir_all(m.path().join("apps/web/static")).unwrap();
        fs::create_dir_all(m.path().join("node_modules/x")).unwrap();
        fs::write(m.path().join("node_modules/x/icon.png"), b"x").unwrap();
        fs::write(m.path().join("apps/web/static/favicon.png"), b"x").unwrap();
        assert_eq!(find_icon(m.path()), Some(m.path().join("apps/web/static/favicon.png")));
    }

}
