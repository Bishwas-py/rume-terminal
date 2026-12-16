use crate::os::Slash;
use crate::intent::settings_words::COLORS;
use crate::agents::registry::all_notes_files;
use crate::state::{watch_once, App};
use crate::storage::saved::{change_saved, data_file, read_saved};
use crate::themes::import::{hex, is_dark, theme_from};
use notify::RecursiveMode;
use serde::Serialize;
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Emitter, Manager, State};

const BUILT_IN: &[(&str, &str)] = &[
    ("system.css", include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/themes/system.css"))),
    ("paper.css", include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/themes/paper.css"))),
    ("night.css", include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/themes/night.css"))),
    ("focus.css", include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/themes/focus.css"))),
];

const GUIDE: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/themes/GUIDE.md"));

#[derive(Serialize)]
pub(crate) struct Themes {
    dir: String,
    list: Vec<String>,
    current: String,
}

fn themes_dir(app: &AppHandle) -> PathBuf {
    static SYNCED: std::sync::Once = std::sync::Once::new();
    let dir = data_file(app, "themes");
    SYNCED.call_once(|| {
        let _ = std::fs::create_dir_all(&dir);
        for (name, body) in BUILT_IN.iter().copied().chain(all_notes_files().into_iter().map(|n| (n, GUIDE))) {
            let p = dir.join(name);
            if std::fs::read_to_string(&p).ok().as_deref() != Some(body) {
                let _ = std::fs::write(p, body);
            }
        }
    });
    dir
}

fn theme_name(name: &str) -> String {
    name.chars().filter(|c| c.is_alphanumeric() || *c == '-' || *c == '_').collect()
}

fn theme_order(mut list: Vec<String>) -> Vec<String> {
    list.sort();
    if let Some(i) = list.iter().position(|n| n == "system") {
        let s = list.remove(i);
        list.insert(0, s);
    }
    list
}

fn theme_file(app: &AppHandle, name: &str) -> Result<PathBuf, String> {
    let clean = theme_name(name);
    if clean.is_empty() {
        return Err("a theme needs a name".into());
    }
    Ok(themes_dir(app).join(format!("{clean}.css")))
}

#[tauri::command]
pub(crate) fn themes(app: AppHandle, st: State<App>) -> Result<Themes, String> {
    let dir = themes_dir(&app);
    let list = theme_order(std::fs::read_dir(&dir)
        .map_err(|e| e.to_string())?
        .flatten()
        .filter_map(|e| e.file_name().to_str()?.strip_suffix(".css").map(String::from))
        .collect());
    let app2 = app.clone();
    watch_once(&st, "\0themes", &dir, RecursiveMode::NonRecursive, move |ev| {
        for p in ev.paths.iter().filter(|p| p.extension().is_some_and(|e| e == "css")) {
            let _ = app2.emit("theme-file", p.file_stem().map(|s| s.slash()));
        }
    })?;
    let current = read_saved(&app).theme;
    let current = if list.contains(&current) { current } else { "system".into() };
    Ok(Themes { dir: dir.slash(), list, current })
}

#[tauri::command]
pub(crate) fn theme_css(app: AppHandle, name: String) -> String {
    theme_file(&app, &name).ok().and_then(|p| std::fs::read_to_string(p).ok()).unwrap_or_default()
}

#[tauri::command]
pub(crate) fn set_theme(app: AppHandle, name: String) -> Result<(), String> {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.set_theme(scheme_of(&theme_css(app.clone(), name.clone())));
    }
    change_saved(&app, |s| s.theme = name)
}

fn scheme_of(css: &str) -> Option<tauri::Theme> {
    let at = css.find("color-scheme:")? + "color-scheme:".len();
    match css[at..].split(';').next()?.trim() {
        "dark" => Some(tauri::Theme::Dark),
        "light" => Some(tauri::Theme::Light),
        _ => None,
    }
}

#[tauri::command]
pub(crate) fn copy_theme(app: AppHandle, from: String, name: String) -> Result<String, String> {
    let to = theme_file(&app, &name)?;
    if to.exists() {
        return Err(format!("{name} already exists"));
    }
    let body = std::fs::read_to_string(theme_file(&app, &from)?).unwrap_or_default();
    std::fs::write(&to, format!("/* {name}, started from {from}. */\n{body}")).map_err(|e| e.to_string())?;
    Ok(to.file_stem().unwrap_or_default().slash())
}

#[tauri::command]
pub(crate) fn colors() -> Vec<(String, String, String)> {
    COLORS.iter().filter(|(n, _, _)| *n != "grey").map(|(n, d, l)| (n.to_string(), d.to_string(), l.to_string())).collect()
}

#[tauri::command]
pub(crate) fn tint(app: AppHandle, bg: String) -> Result<String, String> {
    let h = bg.trim_start_matches('#');
    let full: String = if h.len() == 3 { h.chars().flat_map(|c| [c, c]).collect() } else { h.to_string() };
    let dark = hex(&full).is_some_and(is_dark);
    let fg = if dark { "#e6e8eb" } else { "#1d1d1f" };
    let css = theme_from("tint", &format!("background = #{full}\nforeground = {fg}\n")).ok_or("not a color Rume can use")?;
    std::fs::write(theme_file(&app, "tint")?, css).map_err(|e| e.to_string())?;
    Ok("tint".into())
}

#[tauri::command]
pub(crate) fn install_theme(app: AppHandle, path: String) -> Result<String, String> {
    let from = Path::new(&path);
    let stem = from.file_stem().and_then(|s| s.to_str()).ok_or("not a file")?;
    let to = theme_file(&app, stem)?;
    if from.extension().is_some_and(|e| e.eq_ignore_ascii_case("css")) {
        std::fs::copy(from, &to).map_err(|e| e.to_string())?;
    } else {
        let text = std::fs::read_to_string(from).map_err(|e| e.to_string())?;
        let css = theme_from(stem, &text).ok_or("not a theme Rume can read")?;
        std::fs::write(&to, css).map_err(|e| e.to_string())?;
    }
    Ok(to.file_stem().unwrap_or_default().slash())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_theme_name_keeps_only_letters_digits_dashes_and_underscores() {
        assert_eq!(theme_name("My Theme_2-dark!.css"), "MyTheme_2-darkcss");
        assert_eq!(theme_name("../../etc/passwd"), "etcpasswd");
        assert_eq!(theme_name(" ./ "), "");
    }

    #[test]
    fn themes_list_alphabetically_with_system_first() {
        let names = |l: &[&str]| l.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(theme_order(names(&["paper", "night", "system", "focus"])), names(&["system", "focus", "night", "paper"]));
        assert_eq!(theme_order(names(&["b", "a"])), names(&["a", "b"]));
    }

    #[test]
    fn the_window_follows_the_themes_own_light_or_dark() {
        assert_eq!(scheme_of(":root {\n  color-scheme: dark;\n  --bg: #0f1115;\n}"), Some(tauri::Theme::Dark));
        assert_eq!(scheme_of(":root { color-scheme: light; --bg: #fbf8f1; }"), Some(tauri::Theme::Light));
        assert_eq!(scheme_of(":root { color-scheme: light dark; }"), None);
        assert_eq!(scheme_of(""), None);
    }
}
