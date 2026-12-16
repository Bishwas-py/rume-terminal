use crate::expiring::Expiring;
use crate::git::git_in;
use crate::paths::mtime;
use crate::system::process::off_main;
use crate::terminal::steps::unmarked;
use std::collections::HashMap;
use std::io::Read;
use std::path::Path;
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};

#[tauri::command]
pub(crate) async fn peek(path: String) -> String {
    off_main(move || peek_file(&path)).await.unwrap_or_default()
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
    off_main(move || diff_of(&path)).await.ok().flatten()
}

#[tauri::command]
pub(crate) fn is_folder(path: String) -> bool {
    Path::new(&path).is_dir()
}

#[tauri::command]
pub(crate) async fn read_file(path: String) -> Option<String> {
    off_main(move || {
        if std::fs::metadata(&path).ok()?.len() > 4_000_000 {
            return None;
        }
        let bytes = std::fs::read(&path).ok()?;
        (!looks_binary(&bytes, 8000)).then(|| String::from_utf8_lossy(&bytes).into_owned())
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
    static CACHE: LazyLock<Mutex<HashMap<String, Expiring<Listed>>>> = LazyLock::new(Default::default);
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
                (rel.to_string(), mtime(&root.join(rel)))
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
    Ok((unmarked(&String::from_utf8_lossy(&buf)), start + buf.len() as u64))
}

pub fn looks_binary(bytes: &[u8], window: usize) -> bool {
    bytes[..bytes.len().min(window)].contains(&0)
}

pub fn peek_text(bytes: &[u8], max_lines: usize) -> Option<String> {
    if looks_binary(bytes, 8192) {
        return None;
    }
    Some(String::from_utf8_lossy(bytes).lines().take(max_lines).collect::<Vec<_>>().join("\n"))
}

pub fn rank_files(files: &[(String, u64)], query: &str, limit: usize) -> Vec<String> {
    let q = query.trim().to_lowercase();
    let words: Vec<&str> = q.split_whitespace().collect();
    if words.is_empty() {
        return Vec::new();
    }
    let mut hits: Vec<(u8, u64, &String)> = files
        .iter()
        .filter_map(|(p, at)| {
            let path = p.to_lowercase();
            if !words.iter().all(|w| path.contains(w)) {
                return None;
            }
            let name = path.rsplit('/').next().unwrap_or(&path);
            let stem = name.split('.').next().unwrap_or(name);
            let tier = if stem == q { 3 } else if words.iter().all(|w| name.contains(w)) { 2 } else { 1 };
            Some((tier, *at, p))
        })
        .collect();
    hits.sort_by_key(|&(tier, at, _)| std::cmp::Reverse((tier, at)));
    hits.into_iter().take(limit).map(|h| h.2.clone()).collect()
}

pub(crate) const IGNORED_DIRS: &[&str] = &["node_modules", "target", "__pycache__", "DerivedData", "Pods", "venv"];

pub fn is_ignored(rel: &Path) -> bool {
    let name = rel.file_name().and_then(|n| n.to_str()).unwrap_or("");
    rel.components().any(|c| {
        let c = c.as_os_str().to_str().unwrap_or("");
        c.starts_with('.') || IGNORED_DIRS.contains(&c)
    }) || name.ends_with(".swp") || name.ends_with('~') || name.ends_with(".tmp")
}

pub fn kind_of(path: &Path) -> &'static str {
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
    match ext.as_str() {
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "heic" | "svg" | "bmp" | "tiff" | "ico" => "image",
        "mp4" | "mov" | "webm" | "mkv" | "m4v" | "avi" => "video",
        "wav" | "mp3" | "m4a" | "aac" | "flac" | "ogg" | "opus" => "audio",
        "pdf" | "doc" | "docx" | "pages" | "rtf" | "key" | "ppt" | "pptx" | "xls" | "xlsx" | "numbers" | "epub" | "srt" => "doc",
        "md" | "txt" | "html" | "csv" | "json" => "text",
        "rs" | "py" | "ts" | "js" | "svelte" | "swift" | "go" | "gd" | "c" | "h" | "sh" | "css" | "tsx" | "jsx" => "code",
        _ => "file",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_log_is_read_from_its_tail_then_from_where_the_last_read_stopped() {
        let d = dir_with(&[("run.log", "hello world")]);
        let p = d.path().join("run.log").to_string_lossy().into_owned();
        assert_eq!(read_log(p.clone(), 0), Ok(("hello world".into(), 11)));
        std::fs::write(&p, "hello world more").unwrap();
        assert_eq!(read_log(p.clone(), 11), Ok((" more".into(), 16)));
        assert_eq!(read_log(p.clone(), 99), Ok(("hello world more".into(), 16)), "an offset past the end starts over at the tail");
        let big = "x".repeat(70 * 1024);
        std::fs::write(&p, &big).unwrap();
        let (text, end) = read_log(p.clone(), 0).unwrap();
        assert_eq!((text.len(), end), (64 * 1024, big.len() as u64));
        assert!(read_log(d.path().join("none").to_string_lossy().into_owned(), 0).is_err());
        std::fs::write(&p, "step one\n\u{1e}\nstep two\n").unwrap();
        assert_eq!(read_log(p.clone(), 0), Ok(("step one\nstep two\n".into(), 20)), "step marks never show");
    }

    #[test]
    fn a_zero_byte_inside_the_window_marks_bytes_as_binary() {
        let mut bytes = vec![b'a'; 100];
        assert!(!looks_binary(&bytes, 50));
        bytes[60] = 0;
        assert!(!looks_binary(&bytes, 50));
        assert!(looks_binary(&bytes, 61));
        assert!(looks_binary(&bytes, 8192));
        assert!(!looks_binary(b"", 8000));
    }
    use crate::os::Slash;
    use crate::test_folders::{dir_with, git_at};
    use std::path::PathBuf;

    #[test]
    fn a_subfolder_searches_its_whole_repo() {
        let repo = dir_with(&[]);
        let repo = repo.path();
        std::fs::create_dir_all(repo.join("src/routes")).unwrap();
        std::fs::create_dir_all(repo.join("backend")).unwrap();
        git_at(repo, &["init", "-q"]);
        std::fs::write(repo.join("src/routes/page.svelte"), "x").unwrap();
        std::fs::write(repo.join("backend/main.rs"), "x").unwrap();
        let (root, files) = project_files(&repo.join("backend").to_string_lossy());
        let root = std::fs::canonicalize(root).unwrap();
        assert_eq!(root, std::fs::canonicalize(repo).unwrap());
        assert!(files.iter().any(|(f, _)| f == "src/routes/page.svelte"));
        assert!(files.iter().any(|(f, _)| f == "backend/main.rs"));
        let plain = dir_with(&[]);
        assert!(project_files(&plain.path().to_string_lossy()).1.is_empty());
    }

    #[test]
    fn diffs_show_edits_new_files_and_nothing_outside_git() {
        let d = dir_with(&[]);
        let d = d.path();
        std::fs::create_dir_all(d.join("repo")).unwrap();
        std::fs::create_dir_all(d.join("plain")).unwrap();
        let repo = d.join("repo");
        let git = |args: &[&str]| git_at(&repo, args);
        git(&["init", "-q"]);
        std::fs::write(repo.join("a.txt"), "one\ntwo\n").unwrap();
        std::fs::write(repo.join("same.txt"), "same\n").unwrap();
        git(&["add", "."]);
        git(&["-c", "user.name=t", "-c", "user.email=t@t", "commit", "-qm", "x"]);
        std::fs::write(repo.join("a.txt"), "one\nthree\n").unwrap();
        std::fs::write(repo.join("new.txt"), "fresh\n").unwrap();
        std::fs::write(d.join("plain/b.txt"), "b\n").unwrap();
        let s = |p: PathBuf| p.slash();

        let edit = diff_of(&s(repo.join("a.txt"))).unwrap();
        assert!(edit.contains("-two") && edit.contains("+three"), "{edit}");
        assert!(diff_of(&s(repo.join("new.txt"))).unwrap().contains("+fresh"));
        assert_eq!(diff_of(&s(repo.join("same.txt"))).unwrap(), "");
        assert_eq!(diff_of(&s(d.join("plain/b.txt"))), None);
    }

    #[test]
    fn peek_text_shows_head_and_refuses_binary() {
        assert_eq!(peek_text(b"a\nb\nc\n", 2), Some("a\nb".into()));
        assert_eq!(peek_text(b"PNG\0\x01", 40), None);
    }

    #[test]
    fn project_files_rank_by_name_then_recency() {
        let files: Vec<(String, u64)> = [("docs/readme-setup.md", 10), ("README.md", 5), ("src/readme_parser.rs", 50), ("src/app.ts", 99), ("vendor/readme/old.txt", 1)]
            .iter().map(|(p, t)| (p.to_string(), *t)).collect();
        assert_eq!(rank_files(&files, "readme", 10), ["README.md", "src/readme_parser.rs", "docs/readme-setup.md", "vendor/readme/old.txt"]);
        assert_eq!(rank_files(&files, "README", 1), ["README.md"]);
        assert_eq!(rank_files(&files, "src app", 10), ["src/app.ts"]);
        assert!(rank_files(&files, "nothing", 10).is_empty());
        assert!(rank_files(&files, " ", 10).is_empty());
    }

    #[test]
    fn ignores_build_and_hidden_paths() {
        for p in ["node_modules/a.js", ".git/HEAD", "src-tauri/target/x", ".svelte-kit/o.js", "a/__pycache__/b.pyc", ".DS_Store", "x.swp"] {
            assert!(is_ignored(Path::new(p)), "{p}");
        }
        for p in ["out/frame.png", "src/main.rs", "report.pdf"] {
            assert!(!is_ignored(Path::new(p)), "{p}");
        }
    }

    #[test]
    fn kinds() {
        assert_eq!(kind_of(Path::new("a.WEBP")), "image");
        assert_eq!(kind_of(Path::new("a.mp4")), "video");
        assert_eq!(kind_of(Path::new("a.wav")), "audio");
        assert_eq!(kind_of(Path::new("a.pdf")), "doc");
        assert_eq!(kind_of(Path::new("a.rs")), "code");
        assert_eq!(kind_of(Path::new("Makefile")), "file");
    }
}
