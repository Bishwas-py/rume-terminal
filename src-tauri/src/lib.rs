mod action_bar;
mod agents;
mod answers;
mod clock;
mod expiring;
mod files;
mod git;
mod intent;
mod menu;
mod os;
mod paths;
#[cfg(test)]
mod perf_budgets;
mod projects;
mod screen_text;
mod search;
mod secrets;
mod shell_history;
mod shell_words;
mod short_text;
mod state;
mod storage;
mod system;
mod terminal;
#[cfg(test)]
mod test_folders;
mod themes;
mod view;

use os::Slash;
use paths::home;
use serde::Serialize;
use state::App;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use storage::app_files::move_old_data;
use storage::saved::data_file;
use system::programs::shell_name;
use tauri::{AppHandle, Emitter, Manager};
use terminal::pty;

fn stash(file: &Path, page: &str) {
    let _ = std::fs::write(file, page);
}

fn unstash(file: &Path) -> Option<String> {
    let page = std::fs::read_to_string(file).ok();
    let _ = std::fs::remove_file(file);
    page
}

fn page_path(app: &AppHandle) -> PathBuf {
    data_file(app, "page.json")
}

// WebView2 can drop local storage it has not written to disk yet when the app exits, so the page hands it over first
#[tauri::command]
fn quit_now(app: AppHandle, page: Option<String>) {
    if let Some(p) = page {
        stash(&page_path(&app), &p);
    }
    app.exit(0);
}

#[tauri::command]
fn kept_page(app: AppHandle) -> Option<String> {
    unstash(&page_path(&app))
}

#[derive(Serialize)]
struct Platform {
    win: bool,
    pc: bool,
    home: String,
    machine: &'static str,
    files: &'static str,
    shell: String,
    keys: HashMap<String, String>,
    controls: bool,
    git_help: (&'static str, &'static str),
}

#[tauri::command]
fn platform() -> Platform {
    let keys = os::keys().into_iter().map(|(id, _, accel)| (id, accel)).collect();
    Platform { win: os::WINDOWS, pc: os::PC, home: home().slash(), machine: os::MACHINE, files: os::FILES, shell: shell_name(), keys, controls: os::OWN_CONTROLS, git_help: os::GIT_HELP }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    // Linux on NVIDIA's own driver: WebKitGTK's DMA-BUF renderer often leaves the window blank or crashes it.
    // Other GPUs keep it, since the fallback path measured slower (AMD/Mesa: ~60% CPU instead of ~45% with an agent running).
    #[cfg(target_os = "linux")]
    if std::path::Path::new("/proc/driver/nvidia/version").exists() && std::env::var_os("WEBKIT_DISABLE_DMABUF_RENDERER").is_none() {
        // SAFETY: nothing else runs yet; this is the first line of the program, before GTK or any thread starts.
        unsafe { std::env::set_var("WEBKIT_DISABLE_DMABUF_RENDERER", "1") };
    }
    let builder = tauri::Builder::default();
    // a second launch shows the open window: two copies would each save their own folder list over the other's.
    // The Mac already brings the running app forward, and a preview opened with `open -n` must still start.
    #[cfg(not(target_os = "macos"))]
    let builder = builder.plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
        if let Some(w) = app.get_webview_window("main") {
            let _ = w.unminimize();
            let _ = w.show();
            let _ = w.set_focus();
        }
    }));
    let builder = builder
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_window_state::Builder::default().with_state_flags(tauri_plugin_window_state::StateFlags::all() & !tauri_plugin_window_state::StateFlags::DECORATIONS).build())
        .manage(App::default())
        .setup(|app| {
            if let Ok(dir) = app.path().app_data_dir() {
                if let Some(parent) = dir.parent() {
                    move_old_data(&parent.join("net.webmatrices.burrow"), &dir);
                }
            }
            // the Mac reaches other disks through /Volumes; Windows names each drive, so each one is allowed
            if os::WINDOWS {
                for d in b'A'..=b'Z' {
                    let root = format!("{}:/", d as char);
                    if std::path::Path::new(&root).is_dir() {
                        let _ = app.asset_protocol_scope().allow_directory(&root, true);
                    }
                }
            }
            os::main_window(app)?;
            Ok(())
        });
    let builder = if os::MENU_BAR { builder.menu(menu::menu) } else { builder };
    builder
        .on_menu_event(|app, e| {
            let _ = app.emit("menu", e.id().as_ref());
        })
        .invoke_handler(tauri::generate_handler![platform, projects::sidebar::load, storage::saved::save_log, storage::saved::save_image, system::desktop::copy_image, system::desktop::dropped_paths, search::palette_home, git::clone_repo, action_bar::command_for, intent::commands::understand, intent::commands::is_action, projects::moves::follow_folders, agents::asking::quick_question, agents::tabs::carry_chat, agents::tabs::agent_in_tab, agents::tabs::tab_names, agents::tabs::tab_busy, agents::tabs::copy_last_block, agents::tabs::copy_text, agents::tabs::paste_text, agents::tabs::session_assets, agents::sessions::resume_for, system::desktop::look_up, intent::commands::teach, terminal::runs::run_command, terminal::runs::stop_run, storage::run_log::history, storage::run_log::history_opened, terminal::runs::running_commands, agents::asking::ready_harness, git::git_ready, git::install_git, projects::detect::projects, themes::commands::themes, themes::commands::theme_css, themes::commands::set_theme, themes::commands::copy_theme, themes::commands::install_theme, themes::commands::tint, themes::commands::colors, quit_now, kept_page, intent::commands::phrases, answers::answer_here, projects::sidebar::add_folder, shell_history::index, projects::statements::statements, terminal::suggestions::suggest_now, storage::saved::set_settings, action_bar::tune, projects::about::prompt_extra, projects::sidebar::hide_folder, pty::pty_open, pty::pty_write, pty::pty_parsed, pty::pty_resize, pty::pty_close, pty::move_tab, search::find, agents::asking::ask,agents::sessions::folder_sessions, terminal::tasks::folder_tasks, files::read_log, files::open_file, files::peek, files::is_folder, files::read_file, files::write_file, files::file_diff])
        .build(tauri::generate_context!())
        .expect("error while running Rume")
        .run(|_, e| if matches!(e, tauri::RunEvent::ExitRequested { .. } | tauri::RunEvent::Exit) {
            pty::QUITTING.store(true, std::sync::atomic::Ordering::Relaxed);
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_page_handed_over_at_quit_comes_back_once() {
        let d = tempfile::tempdir().unwrap();
        let file = d.path().join("page.json");
        stash(&file, r#"{"rume-screen-/p":"hello"}"#);
        assert_eq!(unstash(&file).as_deref(), Some(r#"{"rume-screen-/p":"hello"}"#));
        assert_eq!(unstash(&file), None);
    }
}
