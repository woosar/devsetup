//! Starting at the sign-in. The system keeps this setting: in the registry on Windows, as a
//! file in `~/.config/autostart` on Linux.

use tauri::plugin::TauriPlugin;
use tauri::{AppHandle, Wry};
use tauri_plugin_autostart::{MacosLauncher, ManagerExt as _};

use crate::dto::AutostartDto;

/// Starts the app in the tray, without its window.
pub const HIDDEN_FLAG: &str = "--hidden";

pub fn plugin() -> TauriPlugin<Wry> {
    tauri_plugin_autostart::init(MacosLauncher::LaunchAgent, Some(vec![HIDDEN_FLAG]))
}

pub fn state(app: &AppHandle) -> Result<AutostartDto, String> {
    match app.autolaunch().is_enabled() {
        Ok(true) => Ok(AutostartDto::On),
        Ok(false) => Ok(AutostartDto::Off),
        Err(err) => Err(format!("cannot read the autostart setting: {err}")),
    }
}

pub fn set(app: &AppHandle, autostart: AutostartDto) -> Result<(), String> {
    match autostart {
        AutostartDto::On => app.autolaunch().enable(),
        AutostartDto::Off => app.autolaunch().disable(),
    }
    .map_err(|err| format!("cannot change the autostart setting: {err}"))
}
