use crate::agents::asking::ask_harness;
use crate::agents::registry;
use crate::clock::{now, MINUTE_MS};
use crate::os;
use crate::paths::home;
use crate::projects::identity::{describe, project_text};
use crate::short_text::{cap_about, ABOUT_MAX};
use crate::storage::saved::saved_path;
use crate::system::programs::in_shell;
use serde::Serialize;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use tauri::AppHandle;

fn recent_work(folder: &str) -> Option<String> {
    registry::saved_in(&home(), folder, 5).into_iter().find_map(|s| s.title)
        .map(|t| cap_about(&t, ABOUT_MAX)).filter(|t| !t.is_empty())
}

#[derive(Serialize, Clone)]
pub(crate) struct Pr {
    pub(crate) number: u64,
    pub(crate) url: String,
}

#[derive(Serialize, Default)]
pub(crate) struct Extra {
    pub(crate) pr: Option<Pr>,
    pub(crate) about: Option<String>,
}

pub(crate) fn shown_about(cached: &str, local: String) -> String {
    if cached.is_empty() { local } else { cached.to_string() }
}

pub(crate) fn remember_about(cache: &mut HashMap<String, String>, folder: &str, ai: Result<String, String>, local: String) -> String {
    match ai {
        Ok(reply) => {
            let said = cap_about(&reply, ABOUT_MAX);
            cache.insert(folder.to_string(), said.clone());
            said
        }
        Err(_) => local,
    }
}

pub(crate) fn abouts_path(app: &AppHandle) -> PathBuf {
    saved_path(app).with_file_name("about.json")
}

// ponytail: PR lookups cached per folder and branch for 5 minutes; one gh call per new branch.
#[tauri::command]
pub(crate) async fn prompt_extra(app: AppHandle, folder: String, branch: String, harness: String) -> Extra {
    static PRS: Mutex<Option<HashMap<String, (u64, Option<Pr>)>>> = Mutex::new(None);
    let key = format!("{folder}\u{1}{branch}");
    let cached = PRS.lock().unwrap().get_or_insert_with(HashMap::new).get(&key).filter(|(at, _)| now() - at < 5 * MINUTE_MS).map(|(_, p)| p.clone());
    let pr = match cached {
        Some(p) => p,
        None if branch.is_empty() || branch == "main" || branch == "master" => None,
        None => {
            let (f, b) = (folder.clone(), branch.clone());
            let out = tauri::async_runtime::spawn_blocking(move || {
                in_shell(&format!("gh pr view {} --json number,url,state", os::sh_arg(&b))).current_dir(&f).output()
            })
            .await;
            let pr = out.ok().and_then(|o| o.ok()).and_then(|o| serde_json::from_slice::<serde_json::Value>(&o.stdout).ok()).filter(|v| v["state"] == "OPEN").and_then(|v| {
                Some(Pr { number: v["number"].as_u64()?, url: v["url"].as_str()?.to_string() })
            });
            PRS.lock().unwrap().get_or_insert_with(HashMap::new).insert(key, (now(), pr.clone()));
            pr
        }
    };
    let f2 = folder.clone();
    if let Some(about) = tauri::async_runtime::spawn_blocking(move || recent_work(&f2)).await.ok().flatten() {
        return Extra { pr, about: Some(about) };
    }
    let mut abouts: HashMap<String, String> = std::fs::read_to_string(abouts_path(&app)).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
    let about = match abouts.get(&folder) {
        Some(a) => Some(shown_about(&cap_about(a, ABOUT_MAX), describe(Path::new(&folder)))).filter(|a| !a.is_empty()),
        None => {
            let text = project_text(Path::new(&folder));
            let local = describe(Path::new(&folder));
            let ai = if text.len() < 40 {
                Err("too little to go on".to_string())
            } else {
                let prompt = format!("Here is the start of a project's notes:\n{text}\n\nSay what this project is for in 2 to 5 plain lowercase words, at most {ABOUT_MAX} characters, like \"mac-first notes app\". Describe the product, never the framework or starter template. If the notes do not say what the product is, reply with only: none. No period, no quotes, nothing else.");
                tauri::async_runtime::spawn_blocking(move || ask_harness(&harness, &prompt)).await.map_err(|e| e.to_string()).and_then(|r| r)
            };
            let got = remember_about(&mut abouts, &folder, ai, local);
            let _ = std::fs::write(abouts_path(&app), serde_json::to_string(&abouts).unwrap_or_default());
            Some(got).filter(|a| !a.is_empty())
        }
    };
    Extra { pr, about }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_cached_description_falls_back_to_local() {
        assert_eq!(shown_about("", "a budget tracker".into()), "a budget tracker");
        assert_eq!(shown_about("mac-first notes app", "a budget tracker".into()), "mac-first notes app");
    }

    #[test]
    fn failed_ai_description_is_not_cached() {
        let mut cache = HashMap::new();
        assert_eq!(remember_about(&mut cache, "/p/alpha", Err("claude is not installed".into()), "a budget tracker".into()), "a budget tracker");
        assert!(cache.is_empty());
        assert_eq!(remember_about(&mut cache, "/p/beta", Ok("none".into()), "a log viewer".into()), "");
        assert_eq!(cache.get("/p/beta").map(String::as_str), Some(""));
        assert_eq!(remember_about(&mut cache, "/p/gamma", Ok("Mac-first notes app.".into()), String::new()), "mac-first notes app");
        assert_eq!(cache.get("/p/gamma").map(String::as_str), Some("mac-first notes app"));
    }

}
