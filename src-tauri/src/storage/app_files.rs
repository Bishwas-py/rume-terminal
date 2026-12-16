use serde::de::DeserializeOwned;
use serde::Serialize;
use std::collections::HashMap;
use std::path::Path;

pub(crate) fn rename_key<T>(map: &mut HashMap<String, T>, old: &str, new: &str) {
    if let Some(v) = map.remove(old) {
        map.insert(new.to_string(), v);
    }
}

pub(crate) fn read_json<T: DeserializeOwned + Default>(path: &Path) -> T {
    std::fs::read_to_string(path).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}

pub(crate) fn write_json<T: Serialize>(path: &Path, value: &T) {
    let _ = std::fs::write(path, serde_json::to_string(value).unwrap_or_default());
}

pub(crate) fn rename_in_json_map<T: DeserializeOwned + Serialize>(path: &Path, old: &str, new: &str) {
    let mut map: HashMap<String, T> = read_json(path);
    rename_key(&mut map, old, new);
    write_json(path, &map);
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
    fn a_renamed_key_keeps_its_value_and_a_missing_key_changes_nothing() {
        let mut m = HashMap::from([("/a".to_string(), 1), ("/b".to_string(), 2)]);
        rename_key(&mut m, "/a", "/c");
        assert_eq!(m, HashMap::from([("/c".to_string(), 1), ("/b".to_string(), 2)]));
        rename_key(&mut m, "/zz", "/b");
        assert_eq!(m, HashMap::from([("/c".to_string(), 1), ("/b".to_string(), 2)]));
    }

    #[test]
    fn json_files_read_back_what_was_written_and_default_when_missing_or_broken() {
        let d = tempfile::tempdir().unwrap();
        let file = d.path().join("said.json");
        assert_eq!(read_json::<HashMap<String, u64>>(&file), HashMap::new());
        write_json(&file, &HashMap::from([("/p/a".to_string(), 3u64)]));
        assert_eq!(read_json::<HashMap<String, u64>>(&file), HashMap::from([("/p/a".to_string(), 3)]));
        assert_eq!(std::fs::read_to_string(&file).unwrap(), r#"{"/p/a":3}"#);
        std::fs::write(&file, "not json").unwrap();
        assert_eq!(read_json::<Vec<String>>(&file), Vec::<String>::new());
    }

    #[test]
    fn a_renamed_folder_keeps_its_entry_in_a_json_map() {
        let d = tempfile::tempdir().unwrap();
        let file = d.path().join("about.json");
        write_json(&file, &HashMap::from([("/p/old".to_string(), "notes app".to_string()), ("/p/other".to_string(), "x".to_string())]));
        rename_in_json_map::<String>(&file, "/p/old", "/p/new");
        let back: HashMap<String, String> = read_json(&file);
        assert_eq!(back.get("/p/new").map(String::as_str), Some("notes app"));
        assert!(!back.contains_key("/p/old"));
        assert_eq!(back.len(), 2);
    }

    #[test]
    fn old_app_data_moves_once_and_never_overwrites() {
        let root = crate::test_folders::dir_with(&[]);
        let root = root.path();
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
    }

}
