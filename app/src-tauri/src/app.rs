use devsetup::{Environment, Session};
use tauri::{Manager, Window, WindowEvent, generate_context, generate_handler};

use crate::backend::Backend;
use crate::commands;

pub fn run() -> tauri::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let session = Session::from_args(&args).unwrap_or(Session::New);
    let backend = Backend::new(session, Environment::read());
    backend.start();

    tauri::Builder::default()
        .manage(backend)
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
            commands::cancel_run,
            commands::back_to_plan,
            commands::open_log,
            commands::restart_windows,
            commands::postpone_restart,
            commands::quit,
        ])
        .run(generate_context!())
}

/// Quitting ends a run in the middle of a step, so the window asks first.
fn on_window_event(window: &Window, event: &WindowEvent) {
    if let WindowEvent::CloseRequested { api, .. } = event
        && window.state::<Backend>().asks_before_closing()
    {
        api.prevent_close();
    }
}
