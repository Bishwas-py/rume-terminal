use std::fs;
use std::path::{Path, PathBuf};

pub(crate) fn dir_with(name: &str, files: &[(&str, &str)]) -> PathBuf {
    let d = std::env::temp_dir().join(format!("rume-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    for (f, body) in files {
        fs::write(d.join(f), body).unwrap();
    }
    d
}

pub(crate) fn project(at: &Path) {
    fs::create_dir_all(at.join(".git")).unwrap();
}
