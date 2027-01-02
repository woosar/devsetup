//! The icon in the tray.

use std::thread;

use tauri::tray::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager};

use crate::backend::Backend;
use crate::desktop::dotted_icon::dotted;
use crate::desktop::popup::Popup;
use crate::desktop::tray_menu::{self, MenuContent, TrayCommand};
use crate::desktop::{main_window, notification, tray_host};
use crate::tracking::Overview;

const ID: &str = "tray";

/// Linux doesn't report clicks on the icon and always opens the menu, so the menu has the list
/// that the popup shows elsewhere.
pub const SHOWS_LIST_IN_MENU: bool = cfg!(target_os = "linux");

const CONTENT: MenuContent = if SHOWS_LIST_IN_MENU {
    MenuContent::ToolsAndCommands
} else {
    MenuContent::Commands
};

pub fn set_up(app: &AppHandle) -> tauri::Result<()> {
    let menu = tray_menu::build(app, &Overview::default(), CONTENT)?;
    let builder = TrayIconBuilder::with_id(ID)
        .tooltip("devsetup")
        .menu(&menu)
        .show_menu_on_left_click(SHOWS_LIST_IN_MENU)
        .on_menu_event(|app, event| {
            if let Some(command) = TrayCommand::from_id(event.id().as_ref()) {
                carry_out(app, command);
            }
        })
        .on_tray_icon_event(on_click);
    match app.default_window_icon() {
        Some(icon) => builder.icon(icon.clone()),
        None => builder,
    }
    .build(app)
    .map(drop)
}

/// Whether the user can get back to the app through the icon.
#[must_use]
pub fn is_available(app: &AppHandle) -> bool {
    app.tray_by_id(ID).is_some() && tray_host::is_running()
}

pub fn show(app: &AppHandle, overview: &Overview) -> tauri::Result<()> {
    let Some(tray) = app.tray_by_id(ID) else {
        return Ok(());
    };
    let updates = overview.updates().len();
    let icon = app.default_window_icon().map(|icon| match updates {
        0 => icon.clone(),
        _ => dotted(icon),
    });
    tray.set_menu(Some(tray_menu::build(app, overview, CONTENT)?))?;
    tray.set_icon(icon)?;
    tray.set_tooltip(Some(match updates {
        0 => "devsetup".into(),
        count => format!("devsetup: {}", notification::title(count)),
    }))
}

fn on_click(tray: &TrayIcon, event: TrayIconEvent) {
    if let TrayIconEvent::Click {
        button: MouseButton::Left,
        button_state: MouseButtonState::Up,
        rect,
        ..
    } = event
    {
        let app = tray.app_handle();
        // If it can't open, the menu still has everything that leads to the window.
        let _ = app.state::<Popup>().toggle(app, rect);
    }
}

fn carry_out(app: &AppHandle, command: TrayCommand) {
    let backend = app.state::<Backend>();
    match command {
        TrayCommand::Open => main_window::open(app),
        TrayCommand::CheckNow => backend.check_from_tray(),
        TrayCommand::Update => {
            main_window::open(app);
            // Asking sudo takes a moment, and this is the thread that draws.
            let backend = backend.inner().clone();
            thread::spawn(move || backend.update_from_tray());
        }
        TrayCommand::Quit => {
            if backend.asks_before_closing() {
                main_window::open(app);
            } else {
                app.exit(0);
            }
        }
    }
}
