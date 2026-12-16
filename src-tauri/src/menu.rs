use tauri::menu::{Menu, MenuBuilder, MenuItemBuilder, SubmenuBuilder};
use tauri::AppHandle;

pub(crate) fn menu(app: &AppHandle) -> tauri::Result<Menu<tauri::Wry>> {
    let item = |id: &str, text: &str, key: &str| MenuItemBuilder::with_id(id, text).accelerator(key).build(app);
    let app_menu = SubmenuBuilder::new(app, "Rume")
        .about(None)
        .separator()
        .item(&item("settings", "Settings…", "CmdOrCtrl+,")?)
        .separator()
        .services()
        .separator()
        .hide()
        .hide_others()
        .show_all()
        .separator()
        .item(&item("quit", "Quit Rume", "CmdOrCtrl+Q")?)
        .build()?;
    let shell = SubmenuBuilder::new(app, "Shell")
        .item(&item("new_tab", "New Tab", "CmdOrCtrl+T")?)
        .item(&item("browse", "Open Project…", "CmdOrCtrl+O")?)
        .item(&item("open_folder", "Open Folder…", "CmdOrCtrl+Shift+O")?)
        .item(&item("reveal", "Show Folder in Finder", "CmdOrCtrl+Alt+R")?)
        .item(&item("hide_folder", "Remove Folder from Sidebar", "CmdOrCtrl+Alt+Backspace")?)
        .separator()
        .item(&item("close_tab", "Close Tab", "CmdOrCtrl+W")?)
        .separator()
        .item(&item("interrupt", "Send Interrupt", "CmdOrCtrl+.")?)
        .build()?;
    let edit = SubmenuBuilder::new(app, "Edit")
        .undo()
        .redo()
        .separator()
        .cut()
        .copy()
        .paste()
        .item(&item("select_all", "Select All", "CmdOrCtrl+A")?)
        .separator()
        .item(&item("find", "Find…", "CmdOrCtrl+F")?)
        .item(&item("find_sel", "Use Selection for Find", "CmdOrCtrl+E")?)
        .separator()
        .item(&item("keep", "Keep Selection in Log", "CmdOrCtrl+L")?)
        .item(&item("clear", "Clear Scrollback", "CmdOrCtrl+Alt+K")?)
        .build()?;
    let view = SubmenuBuilder::new(app, "View")
        .item(&item("search", "Search Everything…", "CmdOrCtrl+K")?)
        .item(&item("suggest", "Suggest Commands", "CmdOrCtrl+J")?)
        .separator()
        .item(&item("toggle_nav", "Show or Hide Folders", "CmdOrCtrl+B")?)
        .item(&item("toggle_aside", "Show or Hide Log", "CmdOrCtrl+Alt+B")?)
        .separator()
        .item(&item("bigger", "Bigger", "CmdOrCtrl+=")?)
        .item(&item("smaller", "Smaller", "CmdOrCtrl+-")?)
        .item(&item("actual", "Actual Size", "CmdOrCtrl+0")?)
        .separator()
        .item(&item("top", "Scroll to Top", "CmdOrCtrl+Home")?)
        .item(&item("bottom", "Scroll to Bottom", "CmdOrCtrl+End")?)
        .item(&item("page_up", "Page Up", "CmdOrCtrl+PageUp")?)
        .item(&item("page_down", "Page Down", "CmdOrCtrl+PageDown")?)
        .separator()
        .fullscreen()
        .build()?;
    let mut window = SubmenuBuilder::new(app, "Window")
        .minimize()
        .separator()
        .item(&item("next_tab", "Show Next Tab", "CmdOrCtrl+Shift+]")?)
        .item(&item("prev_tab", "Show Previous Tab", "CmdOrCtrl+Shift+[")?)
        .separator();
    for n in 1..=9 {
        window = window.item(&item(&format!("tab_{n}"), &format!("Tab {n}"), &format!("CmdOrCtrl+{n}"))?);
    }
    let window = window
        .separator()
        .item(&item("prev_folder", "Previous Folder", "CmdOrCtrl+Up")?)
        .item(&item("next_folder", "Next Folder", "CmdOrCtrl+Down")?)
        .build()?;
    MenuBuilder::new(app).item(&app_menu).item(&shell).item(&edit).item(&view).item(&window).build()
}
