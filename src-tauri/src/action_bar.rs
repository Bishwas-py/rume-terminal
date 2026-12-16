use crate::agents::asking::{ask_harness, ask_off_main, bullets, folder_context};
use crate::system::process::off_main;
use crate::intent::settings_words::settings_patch;
use crate::os;
use crate::paths::{home, name_of, or_home, real_links};
use crate::projects::identity::category;
use crate::shell_words::bare_command;
use crate::system::programs::shell_name;
use crate::terminal::suggestions::needs_ok;
use std::path::Path;

#[tauri::command]
pub(crate) async fn command_for(request: String, folder: String, projects: Vec<String>, seen: Vec<String>, harness: String) -> Result<(String, bool), String> {
    let folder = or_home(folder);
    let reply = off_main(move || {
        let list: String = projects.iter().take(60).map(|p| format!("- {} ({}) {p}\n", name_of(p), category(Path::new(p)))).collect();
        let seen = real_links(seen, &home());
        let seen = if seen.is_empty() { String::new() } else {
            format!("Links and files recently shown in their terminal, newest last. Use one only when the request clearly refers to something shown there (the preview, that page, that link); otherwise ignore this list:\n{}\n\n", bullets(&seen))
        };
        let here = folder_context(Path::new(&folder));
        let (machine, sh, launch) = (os::MACHINE, shell_name(), os::launch_hint(os::WINDOWS));
        let prompt = format!(
            "You are the action bar of a {machine} terminal app. Make the request happen; never just print information.\n\
             Request: {request}\n\n\
             If it means finding or opening one of their projects, reply exactly: OPEN <absolute path>\n\
             If it means finding earlier work inside the app (a Claude session or conversation, a prompt, a note, a file), reply exactly: FIND <the few words to search for>\n\
             Otherwise reply one {sh} command that does it, run from {folder}. {launch}\n\
             Read the folder's current state below and include every step the request needs to succeed from that state, \
             chained with &&. Where a step needs words (a message, a name), write real ones from the actual content. \
             When a tool can print machine readable output (JSON, porcelain, a format flag), ask it for that.\n\n\
             The folder right now:\n{here}\n\n\
             {seen}\
             Their projects, most recent first:\n{list}\n\
             Reply with the command only, no explanation, no markdown. Never use sudo."
        );
        ask_harness(&harness, &prompt)
    })
    .await??;
    let cmd = bare_command(&reply);
    if cmd.is_empty() { Err("no command came back".into()) } else { Ok((cmd.clone(), needs_ok(&cmd))) }
}

#[tauri::command]
pub(crate) async fn tune(request: String, current: serde_json::Value, themes: Vec<String>, harness: String) -> Result<serde_json::Value, String> {
    if let Some(patch) = settings_patch(&request, &current, &themes) {
        return Ok(patch);
    }
    if harness.is_empty() {
        return Err("try words like: bigger text, light theme, a bit see-through, hide the sidebar, turn off suggestions".into());
    }
    let prompt = format!(
        "A terminal app has these settings, with their current values:\n{current}\n\
         Meanings: see_through is how much of the blurred desktop shows through, in percent (0 to 60, a bit is about 15); \
         font_size is in px (0 means the theme default, normal is 13); font is a monospace font name (empty means the theme default); \
         suggest_on_open shows command suggestions when a tab opens; prompt_row draws the project row above the prompt; \
         combined_tabs puts every project's sessions in one tab bar, so ⌘1 to ⌘9 reach any session; \
         theme is one of {themes:?}; folders and log show or hide the side panels; ai turns the AI helper on or off; \
         bg is a background color as #rrggbb, used when they ask for a color (pick a calm shade that keeps text readable).\n\
         The user asks: \"{request}\"\n\
         Reply with only a JSON object holding the keys to change and their new values. No prose."
    );
    let out = ask_off_main(harness, prompt).await?;
    let json = json_object_in(&out).ok_or("the model did not return settings")?;
    serde_json::from_str(json).map_err(|e| e.to_string())
}

fn json_object_in(text: &str) -> Option<&str> {
    let (a, b) = (text.find('{')?, text.rfind('}')?);
    (a < b).then(|| &text[a..=b])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_json_object_is_cut_out_of_a_chatty_reply() {
        assert_eq!(json_object_in("Sure! {\"theme\": \"night\"} done"), Some("{\"theme\": \"night\"}"));
        assert_eq!(json_object_in("```json\n{\"a\": {\"b\": 1}}\n```"), Some("{\"a\": {\"b\": 1}}"));
        assert_eq!(json_object_in("no settings"), None);
        assert_eq!(json_object_in("} backwards {"), None);
    }
}
