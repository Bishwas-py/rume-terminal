use crate::agents::asking::harness;
use crate::agents::sessions::{kept_sessions, read_histories};
use crate::clock::now;
use crate::os::Slash;
use crate::paths::{home, name_of};
use crate::projects::detect::{common_roots, is_root, project_count, shared_parents};
use crate::projects::icons::find_icon;
use crate::projects::identity::{category, project_id};
use crate::projects::moves::{find_moved, relink};
use crate::projects::statements::read_said;
use crate::state::App;
use crate::storage::activity::activity_path;
use crate::storage::saved::{read_saved, saved_path, write_saved, Entry, Settings};
use crate::system::programs::shell_name;
use serde::Serialize;
use std::path::Path;
use tauri::{AppHandle, Manager, State};

#[derive(Serialize)]
pub(crate) struct Folder {
    pub(crate) path: String,
    pub(crate) name: String,
    pub(crate) last: String,
    pub(crate) at: u64,
    pub(crate) icon: Option<String>,
    pub(crate) category: String,
    pub(crate) harness: String,
    pub(crate) root: bool,
    pub(crate) said: Option<String>,
    pub(crate) pinned: bool,
    pub(crate) missing: bool,
}

impl Folder {
    fn new(path: &str, last: String, at: u64, harness: &str) -> Self {
        Folder { path: path.into(), name: name_of(path), last, at, icon: None, category: String::new(), harness: harness.into(), root: false, said: None, pinned: false, missing: false }
    }
}

#[derive(Serialize)]
pub(crate) struct Loaded {
    pub(crate) folders: Vec<Folder>,
    pub(crate) log: Vec<Entry>,
    pub(crate) harness: String,
    pub(crate) indexed: bool,
    pub(crate) settings: Settings,
    pub(crate) moved: Vec<(String, String)>,
}

// ponytail: the first installed agent that can answer, in registry order; true "last used" needs per-session tracking of which agent ran.
#[tauri::command]
pub(crate) fn load(app: AppHandle, st: State<App>) -> Loaded {
    let mut saved = read_saved(&app);
    if !saved.notes.is_empty() {
        let old: Vec<Entry> = saved.notes.drain(..).map(|text| Entry { text, folder: String::new(), at: now(), image: String::new(), images: Vec::new() }).collect();
        saved.log.extend(old);
        let _ = write_saved(&app, &saved);
    }
    let (recent, prompts, stamps) = read_histories();
    *st.history_at.lock().unwrap() = stamps;
    *st.prompts.lock().unwrap() = prompts;
    let agent = harness();
    let warm = app.clone();
    std::thread::spawn(move || { kept_sessions(&warm.state::<App>()); });
    let activity = std::fs::read_to_string(activity_path(&app)).unwrap_or_default();
    let lines: Vec<&str> = activity.lines().collect();
    *st.events.lock().unwrap() = lines[lines.len().saturating_sub(20_000)..].iter().filter_map(|l| serde_json::from_str(l).ok()).collect();
    let h = home();
    let hs = h.slash();
    if !saved.seeded {
        let first: Vec<String> = recent.iter().map(|r| r.path.clone())
            .filter(|p| !saved.hidden.contains(p) && !saved.folders.contains(p) && Path::new(p).is_dir() && !is_root(Path::new(p), &h))
            .take(3).collect();
        saved.folders.extend(first);
        saved.seeded = true;
        let _ = write_saved(&app, &saved);
    }
    let (mut moved, mut changed) = (Vec::new(), false);
    for p in saved.folders.clone() {
        let path = Path::new(&p);
        if path.is_dir() {
            if let Some(id) = project_id(path).filter(|id| saved.ids.get(&p) != Some(id)) {
                saved.ids.insert(p, id);
                changed = true;
            }
        } else if !saved.lost.contains(&p) {
            changed = true;
            match find_moved(path, saved.ids.get(&p).map(String::as_str), &h, &saved.folders) {
                Some(new) => {
                    let new = new.slash();
                    relink(&app, &st, &mut saved, &p, &new);
                    moved.push((p, new));
                }
                None => saved.lost.push(p),
            }
        }
    }
    if changed {
        let _ = write_saved(&app, &saved);
    }
    let sh = shell_name();
    let sh = sh.as_str();
    let mut folders = vec![Folder { root: true, name: "~".into(), ..Folder::new(&hs, String::new(), 0, sh) }];
    let own = saved_path(&app).parent().map(|d| d.slash()).unwrap_or_default();
    let shown = |p: &String| !saved.hidden.contains(p) && (own.is_empty() || !p.starts_with(&own));
    folders.extend(saved.roots.iter().filter(|p| **p != hs && shown(p)).map(|p| Folder { root: true, ..Folder::new(p, String::new(), 0, sh) }));
    folders.extend(saved.folders.iter().filter(|p| shown(p) && !folders.iter().any(|f| &f.path == *p)).map(|p| Folder { missing: !Path::new(p).is_dir(), ..Folder::new(p, String::new(), now(), sh) }).collect::<Vec<_>>());
    for r in recent.into_iter().filter(|r| shown(&r.path) && Path::new(&r.path).is_dir()).take(30) {
        if let Some(f) = folders.iter_mut().find(|f| f.path == r.path) {
            if f.at < r.at {
                (f.last, f.at) = (r.last, r.at);
            }
            continue;
        }
        let root = !saved.not_roots.contains(&r.path) && is_root(Path::new(&r.path), &h);
        folders.push(Folder { root, ..Folder::new(&r.path, r.last, r.at, if root { sh } else { &agent }) });
    }
    let projects: Vec<&str> = folders.iter().filter(|f| !f.root && !f.missing).map(|f| f.path.as_str()).collect();
    let usual = common_roots(&h).into_iter().map(|p| p.slash());
    let mut seen = std::collections::HashSet::new();
    let mut found: Vec<String> = shared_parents(&projects).into_iter().chain(usual)
        .filter(|p| seen.insert(p.to_lowercase()) && *p != hs && shown(p) && !saved.not_roots.contains(p) && !folders.iter().any(|f| f.path == *p) && is_root(Path::new(p), &h))
        .collect();
    found.sort_by_cached_key(|p| std::cmp::Reverse(project_count(Path::new(p))));
    let at = folders.iter().take_while(|f| f.root).count();
    for (i, p) in found.iter().enumerate() {
        folders.insert(at + i, Folder { root: true, ..Folder::new(p, String::new(), 0, sh) });
    }
    let said = read_said(&app);
    for f in folders.iter_mut().filter(|f| !f.root) {
        f.icon = find_icon(Path::new(&f.path)).map(|p| p.slash());
        f.category = category(Path::new(&f.path)).into();
        f.said = said.get(&f.path).map(|s| s.text.clone());
        f.pinned = saved.folders.contains(&f.path);
    }
    Loaded { folders, log: saved.log, harness: harness(), indexed: saved.indexed, settings: saved.settings, moved }
}

#[tauri::command]
pub(crate) fn add_folder(app: AppHandle, path: String) -> Result<(Option<String>, String), String> {
    let mut s = read_saved(&app);
    s.hidden.retain(|p| *p != path);
    if !s.folders.contains(&path) {
        s.folders.insert(0, path.clone());
    }
    write_saved(&app, &s)?;
    Ok((find_icon(Path::new(&path)).map(|p| p.slash()), category(Path::new(&path)).into()))
}

#[tauri::command]
pub(crate) fn hide_folder(app: AppHandle, path: String) -> Result<(), String> {
    let mut s = read_saved(&app);
    s.folders.retain(|p| *p != path);
    write_saved(&app, &s)
}
