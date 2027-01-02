//! The window with the plan. It stays loaded while it is hidden.

use tauri::{AppHandle, Manager};

/// As in `tauri.conf.json`, which doesn't name it.
pub const LABEL: &str = "main";

/// Shows the window and brings it to the front.
pub fn open(app: &AppHandle) {
    if let Some(window) = app.get_webview_window(LABEL) {
        // Each can fail on its own, such as the focus where the desktop decides about it.
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

pub fn hide(app: &AppHandle) {
    if let Some(window) = app.get_webview_window(LABEL) {
        let _ = window.hide();
    }
}
