use crate::os;
use tauri::menu::{Menu, MenuBuilder, MenuItemBuilder, SubmenuBuilder};
use tauri::AppHandle;

fn label_and_key<'a>(keys: &'a [(String, String, String)], id: &str) -> (&'a str, &'a str) {
    keys.iter().find(|(i, _, _)| i == id).map(|(_, text, key)| (text.as_str(), key.as_str())).unwrap_or_else(|| panic!("{id} is missing from os::KEYS"))
}

pub(crate) fn menu(app: &AppHandle) -> tauri::Result<Menu<tauri::Wry>> {
    let keys = os::keys();
    let item = |id: &str| {
        let (text, key) = label_and_key(&keys, id);
        MenuItemBuilder::with_id(id, text).accelerator(key).build(app)
    };
    let app_menu = SubmenuBuilder::new(app, "Rume")
        .about(None)
        .separator()
        .item(&item("settings")?)
        .separator()
        .services()
        .separator()
        .hide()
        .hide_others()
        .show_all()
        .separator()
        .item(&item("quit")?)
        .build()?;
    let shell = SubmenuBuilder::new(app, "Shell")
        .item(&item("new_tab")?)
        .item(&item("browse")?)
        .item(&item("open_folder")?)
        .item(&item("reveal")?)
        .item(&item("hide_folder")?)
        .separator()
        .item(&item("close_tab")?)
        .separator()
        .item(&item("interrupt")?)
        .build()?;
    let edit = SubmenuBuilder::new(app, "Edit")
        .undo()
        .redo()
        .separator()
        .cut()
        .copy()
        .paste()
        .item(&item("select_all")?)
        .separator()
        .item(&item("find")?)
        .item(&item("find_sel")?)
        .separator()
        .item(&item("keep")?)
        .item(&item("clear")?)
        .build()?;
    let view = SubmenuBuilder::new(app, "View")
        .item(&item("search")?)
        .item(&item("suggest")?)
        .separator()
        .item(&item("toggle_nav")?)
        .item(&item("toggle_aside")?)
        .separator()
        .item(&item("bigger")?)
        .item(&item("smaller")?)
        .item(&item("actual")?)
        .separator()
        .item(&item("top")?)
        .item(&item("bottom")?)
        .item(&item("page_up")?)
        .item(&item("page_down")?)
        .separator()
        .fullscreen()
        .build()?;
    let mut window = SubmenuBuilder::new(app, "Window")
        .minimize()
        .separator()
        .item(&item("next_tab")?)
        .item(&item("prev_tab")?)
        .separator();
    for n in 1..=9 {
        window = window.item(&item(&format!("tab_{n}"))?);
    }
    let window = window
        .separator()
        .item(&item("prev_folder")?)
        .item(&item("next_folder")?)
        .build()?;
    MenuBuilder::new(app).item(&app_menu).item(&shell).item(&edit).item(&view).item(&window).build()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_mac_menu_takes_its_labels_and_shortcuts_from_the_key_table() {
        let keys = crate::os::keys_on(false);
        let mac = [
            ("settings", "Settings…", "CmdOrCtrl+,"), ("quit", "Quit Rume", "CmdOrCtrl+Q"),
            ("new_tab", "New Tab", "CmdOrCtrl+T"), ("browse", "Open Project…", "CmdOrCtrl+O"), ("open_folder", "Open Folder…", "CmdOrCtrl+Shift+O"),
            ("hide_folder", "Remove Folder from Sidebar", "CmdOrCtrl+Alt+Backspace"), ("close_tab", "Close Tab", "CmdOrCtrl+W"), ("interrupt", "Send Interrupt", "CmdOrCtrl+."),
            ("select_all", "Select All", "CmdOrCtrl+A"), ("find", "Find…", "CmdOrCtrl+F"), ("find_sel", "Use Selection for Find", "CmdOrCtrl+E"),
            ("keep", "Keep Selection in Log", "CmdOrCtrl+L"), ("clear", "Clear Scrollback", "CmdOrCtrl+Alt+K"),
            ("search", "Search Everything…", "CmdOrCtrl+K"), ("suggest", "Suggest Commands", "CmdOrCtrl+J"),
            ("toggle_nav", "Show or Hide Folders", "CmdOrCtrl+B"), ("toggle_aside", "Show or Hide Log", "CmdOrCtrl+Alt+B"),
            ("bigger", "Bigger", "CmdOrCtrl+="), ("smaller", "Smaller", "CmdOrCtrl+-"), ("actual", "Actual Size", "CmdOrCtrl+0"),
            ("top", "Scroll to Top", "CmdOrCtrl+Home"), ("bottom", "Scroll to Bottom", "CmdOrCtrl+End"), ("page_up", "Page Up", "CmdOrCtrl+PageUp"), ("page_down", "Page Down", "CmdOrCtrl+PageDown"),
            ("next_tab", "Show Next Tab", "CmdOrCtrl+Shift+]"), ("prev_tab", "Show Previous Tab", "CmdOrCtrl+Shift+["),
            ("tab_1", "Tab 1", "CmdOrCtrl+1"), ("tab_9", "Tab 9", "CmdOrCtrl+9"),
            ("prev_folder", "Previous Folder", "CmdOrCtrl+Up"), ("next_folder", "Next Folder", "CmdOrCtrl+Down"),
        ];
        for (id, text, key) in mac {
            assert_eq!(label_and_key(&keys, id), (text, key), "{id}");
        }
        if !crate::os::WINDOWS {
            assert_eq!(label_and_key(&keys, "reveal"), ("Show Folder in Finder", "CmdOrCtrl+Alt+R"));
        }
    }
}
