use std::collections::HashMap;
use std::path::Path;

pub(crate) fn rename_key<T>(map: &mut HashMap<String, T>, old: &str, new: &str) {
    if let Some(v) = map.remove(old) {
        map.insert(new.to_string(), v);
    }
}

pub fn move_old_data(old: &Path, new: &Path) -> bool {
    if new.exists() || !old.is_dir() {
        return false;
    }
    new.parent().is_some_and(|p| std::fs::create_dir_all(p).is_ok()) && std::fs::rename(old, new).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;


    #[test]
    fn old_app_data_moves_once_and_never_overwrites() {
        let root = std::env::temp_dir().join(format!("rume-move-{}", std::process::id()));
        let (old, new) = (root.join("old"), root.join("new"));
        std::fs::create_dir_all(&old).unwrap();
        std::fs::write(old.join("saved.json"), "{}").unwrap();
        assert!(move_old_data(&old, &new));
        assert!(new.join("saved.json").exists() && !old.exists());
        std::fs::create_dir_all(&old).unwrap();
        std::fs::write(old.join("saved.json"), "stale").unwrap();
        assert!(!move_old_data(&old, &new));
        assert_eq!(std::fs::read_to_string(new.join("saved.json")).unwrap(), "{}");
        assert!(!move_old_data(&root.join("missing"), &root.join("other")));
        std::fs::remove_dir_all(&root).unwrap();
    }

}
