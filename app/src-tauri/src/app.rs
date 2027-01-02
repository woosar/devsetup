use devsetup::{Environment, Session};
use tauri::{App, AppHandle, Manager, Window, WindowEvent, generate_context, generate_handler};

use crate::backend::{Backend, Opening};
use crate::commands;
use crate::desktop::{self, Popup, autostart, main_window, popup, tray};

/// What the arguments of a start say. Anything else counts as a normal start.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct StartArgs {
    session: Session,
    opening: Opening,
}

impl From<&[String]> for StartArgs {
    fn from(args: &[String]) -> Self {
        let (hidden, others): (Vec<String>, Vec<String>) = args
            .iter()
            .cloned()
            .partition(|arg| arg == autostart::HIDDEN_FLAG);
        Self {
            session: Session::from_args(&others).unwrap_or(Session::New),
            opening: if hidden.is_empty() {
                Opening::InWindow
            } else {
                Opening::InTray
            },
        }
    }
}

pub fn run() -> tauri::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let start = StartArgs::from(args.as_slice());
    let backend = Backend::new(start.session, Environment::read());

    tauri::Builder::default()
        // The first one, so that a second start ends before it does anything else.
        .plugin(tauri_plugin_single_instance::init(|app, args, _| {
            started_again(app, StartArgs::from(args.get(1..).unwrap_or_default()));
        }))
        .plugin(tauri_plugin_notification::init())
        .plugin(autostart::plugin())
        .manage(backend)
        .manage(Popup::default())
        .setup(move |app| set_up(app, start.opening))
        .on_window_event(on_window_event)
        .invoke_handler(generate_handler![
            commands::connect,
            commands::check_steps,
            commands::toggle_step,
            commands::toggle_all_steps,
            commands::switch_track,
            commands::change_option,
            commands::terminal_themes,
            commands::request_run,
            commands::confirm_password,
            commands::refuse_password,
            commands::cancel_run,
            commands::back_to_plan,
            commands::open_log,
            commands::restart_windows,
            commands::postpone_restart,
            commands::open_terminal,
            commands::close_terminal,
            commands::connect_terminal,
            commands::resize_terminal,
            commands::type_in_terminal,
            commands::terminal_drawn,
            commands::request_quit,
            commands::quit,
            commands::app_settings,
            commands::set_check_interval,
            commands::set_autostart,
            commands::connect_popup,
            commands::open_window,
            commands::update_tools,
        ])
        .run(generate_context!())
}

fn set_up(app: &mut App, opening: Opening) -> Result<(), Box<dyn std::error::Error>> {
    let app = app.handle();
    let backend = app.state::<Backend>();
    desktop::set_up(app, backend.signals())?;
    match opening {
        Opening::InWindow => main_window::open(app),
        Opening::InTray => desktop::open_without_tray(app.clone()),
    }
    backend.start(opening);
    Ok(())
}

/// Brings the window of this instance forward instead of opening a second one.
fn started_again(app: &AppHandle, start: StartArgs) {
    match start.session {
        Session::Resumed => app
            .state::<Backend>()
            .change(|workspace| workspace.resume()),
        Session::New => {}
    }
    match start.opening {
        Opening::InWindow => main_window::open(app),
        Opening::InTray => {}
    }
}

/// X keeps the app in the tray. Without a tray it quits, which ends a run in the middle of a
/// step and whatever runs in the terminal, so the window asks first.
fn on_window_event(window: &Window, event: &WindowEvent) {
    let app = window.app_handle();
    match (window.label(), event) {
        (main_window::LABEL, WindowEvent::CloseRequested { api, .. }) => {
            if tray::is_available(app) {
                api.prevent_close();
                main_window::hide(app);
            } else if app.state::<Backend>().asks_before_closing() {
                api.prevent_close();
            }
        }
        (popup::LABEL, WindowEvent::CloseRequested { api, .. }) => {
            api.prevent_close();
            app.state::<Popup>().hide(app);
        }
        (popup::LABEL, WindowEvent::Focused(false)) => app.state::<Popup>().hide(app),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn start(args: &[&str]) -> StartArgs {
        let args: Vec<String> = args.iter().map(|arg| (*arg).into()).collect();
        StartArgs::from(args.as_slice())
    }

    #[test]
    fn the_hidden_flag_goes_with_every_session() {
        assert_eq!(start(&[]).opening, Opening::InWindow);
        assert_eq!(start(&["--hidden"]).opening, Opening::InTray);
        assert_eq!(start(&["--hidden"]).session, Session::New);
        assert_eq!(start(&["--resume"]).session, Session::Resumed);
        assert_eq!(start(&["--resume"]).opening, Opening::InWindow);
    }
}
