use crate::os;

#[cfg(not(windows))]
#[tauri::command]
pub(crate) fn dropped_paths() -> Vec<String> {
    #[cfg(target_os = "macos")]
    unsafe {
        use objc2::ClassType;
        use objc2_app_kit::{NSPasteboard, NSPasteboardNameDrag};
        use objc2_foundation::{NSArray, NSURL};
        let pb = NSPasteboard::pasteboardWithName(NSPasteboardNameDrag);
        let Some(items) = pb.readObjectsForClasses_options(&NSArray::from_slice(&[NSURL::class()]), None) else { return Vec::new() };
        items
            .iter()
            .filter_map(|i| i.downcast_ref::<NSURL>().filter(|u| u.isFileURL()).and_then(|u| u.filePathURL()).and_then(|u| u.path()))
            .map(|p| p.to_string())
            .collect()
    }
    #[cfg(not(target_os = "macos"))]
    Vec::new()
}

// The page posts the dropped files just before asking, and the message may land a moment after the ask.
// Off the main thread: WebView2 hands over the message there.
#[cfg(windows)]
#[tauri::command]
pub(crate) async fn dropped_paths() -> Vec<String> {
    tauri::async_runtime::spawn_blocking(|| {
        for _ in 0..40 {
            if let Some(paths) = os::DROPPED.lock().unwrap().take() {
                return paths;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        Vec::new()
    }).await.unwrap_or_default()
}

#[tauri::command]
pub(crate) fn copy_image(path: String) -> Result<(), String> {
    os::copy_image(&path)
}

#[tauri::command]
pub(crate) fn look_up(window: tauri::WebviewWindow, word: String, x: f64, y: f64, font: String, size: f64) -> Result<(), String> {
    os::look_up(&window, word, x, y, font, size)
}
