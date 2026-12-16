use crate::{core, git_in, peek_text};
use std::collections::HashMap;
use std::io::Read;
use std::path::Path;
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant, UNIX_EPOCH};

#[tauri::command]
pub(crate) async fn peek(path: String) -> String {
    tauri::async_runtime::spawn_blocking(move || peek_file(&path)).await.unwrap_or_default()
}

pub(crate) fn diff_of(path: &str) -> Option<String> {
    let p = Path::new(path);
    let run = git_in(p.parent()?);
    if run(&["rev-parse", "--git-dir"]).is_empty() {
        return None;
    }
    let name = p.file_name()?.to_str()?;
    if !run(&["ls-files", "--", name]).is_empty() {
        return Some(run(&["diff", "HEAD", "--", name]));
    }
    let text = std::fs::read_to_string(p).ok()?;
    Some(format!("new file, not committed yet\n@@ @@\n{}", text.lines().map(|l| format!("+{l}\n")).collect::<String>()))
}

#[tauri::command]
pub(crate) async fn file_diff(path: String) -> Option<String> {
    tauri::async_runtime::spawn_blocking(move || diff_of(&path)).await.ok().flatten()
}

#[tauri::command]
pub(crate) fn is_folder(path: String) -> bool {
    Path::new(&path).is_dir()
}

#[tauri::command]
pub(crate) async fn read_file(path: String) -> Option<String> {
    tauri::async_runtime::spawn_blocking(move || {
        if std::fs::metadata(&path).ok()?.len() > 4_000_000 {
            return None;
        }
        let bytes = std::fs::read(&path).ok()?;
        (!bytes.iter().take(8000).any(|&b| b == 0)).then(|| String::from_utf8_lossy(&bytes).into_owned())
    })
    .await
    .ok()
    .flatten()
}

#[tauri::command]
pub(crate) async fn write_file(path: String, text: String) -> Result<(), String> {
    std::fs::write(&path, text).map_err(|e| e.to_string())
}

type Listed = (String, Vec<(String, u64)>);

pub(crate) fn project_files(dir: &str) -> Listed {
    static CACHE: LazyLock<Mutex<HashMap<String, core::Recent<Listed>>>> = LazyLock::new(Default::default);
    let mut cache = CACHE.lock().unwrap();
    cache.entry(dir.to_string()).or_default().get(Instant::now(), Duration::from_secs(15), || {
        let top = git_in(Path::new(dir))(&["rev-parse", "--show-toplevel"]).trim().to_string();
        if top.is_empty() {
            return (dir.to_string(), Vec::new());
        }
        let root = Path::new(&top);
        let files = git_in(root)(&["ls-files", "-co", "--exclude-standard"])
            .lines()
            .take(20_000)
            .map(|rel| {
                let at = std::fs::metadata(root.join(rel)).and_then(|m| m.modified()).ok()
                    .and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_millis() as u64);
                (rel.to_string(), at)
            })
            .collect();
        (top, files)
    }).clone()
}

fn peek_file(path: &str) -> String {
    let p = Path::new(path);
    let file = if p.is_dir() { ["README.md", "readme.md"].iter().map(|f| p.join(f)).find(|f| f.is_file()) } else { Some(p.to_path_buf()) };
    let mut buf = Vec::new();
    file.and_then(|f| std::fs::File::open(f).ok()).and_then(|f| f.take(16 * 1024).read_to_end(&mut buf).ok());
    peek_text(&buf, 40).unwrap_or_default()
}

#[tauri::command]
pub(crate) fn open_file(path: String, reveal: bool) -> Result<(), String> {
    if reveal { tauri_plugin_opener::reveal_item_in_dir(&path) } else { tauri_plugin_opener::open_path(&path, None::<&str>) }.map_err(|e| e.to_string())
}

#[tauri::command]
pub(crate) fn read_log(path: String, from: u64) -> Result<(String, u64), String> {
    use std::io::{Seek, SeekFrom};
    let mut f = std::fs::File::open(&path).map_err(|e| e.to_string())?;
    let len = f.metadata().map_err(|e| e.to_string())?.len();
    let start = if from == 0 || from > len { len.saturating_sub(64 * 1024) } else { from };
    f.seek(SeekFrom::Start(start)).map_err(|e| e.to_string())?;
    let mut buf = Vec::new();
    f.take(1 << 20).read_to_end(&mut buf).map_err(|e| e.to_string())?;
    Ok((String::from_utf8_lossy(&buf).into_owned(), start + buf.len() as u64))
}
