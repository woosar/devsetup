//! What the app shows outside its window: the icon in the tray with its menu and popup, and
//! the notifications. It follows what the backend signals.

pub mod autostart;
mod dotted_icon;
pub mod main_window;
mod notification;
mod place;
pub mod popup;
pub mod tray;
mod tray_host;
mod tray_menu;

use std::sync::mpsc::Receiver;
use std::thread;
use std::time::Duration;

use tauri::{AppHandle, Manager};

use crate::backend::Signal;

pub use popup::Popup;

/// At the sign-in, the app can start before the desktop has its tray.
const TRAY_ATTEMPTS: u32 = 30;
const TRAY_PAUSE: Duration = Duration::from_secs(1);

/// Puts the icon in the tray and keeps it current.
pub fn set_up(app: &AppHandle, signals: Receiver<Signal>) -> tauri::Result<()> {
    tray::set_up(app)?;
    if !tray::SHOWS_LIST_IN_MENU {
        popup::set_up(app)?;
    }
    let app = app.clone();
    thread::spawn(move || {
        for signal in signals {
            match signal {
                Signal::Overview(overview) => {
                    app.state::<Popup>().show(&overview);
                    // The old menu stays, and the next change tries again.
                    let _ = tray::show(&app, &overview);
                }
                Signal::News(updates) => notification::announce(&app, &updates),
            }
        }
    });
    Ok(())
}

/// Opens the window of a hidden start if no tray turns up, or nothing would lead to it.
pub fn open_without_tray(app: AppHandle) {
    thread::spawn(move || {
        let has_tray = (0..TRAY_ATTEMPTS).any(|attempt| {
            if attempt > 0 {
                thread::sleep(TRAY_PAUSE);
            }
            tray::is_available(&app)
        });
        if !has_tray {
            main_window::open(&app);
        }
    });
}
