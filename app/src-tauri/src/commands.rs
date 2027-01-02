//! What the window can ask for, each with one wrapper in `app/src/lib/invocations.ts`. They
//! are `async` so that none of them runs on the thread that draws the window. An error is a
//! sentence for the user.

use devsetup::{PALETTES, Step};
use tauri::ipc::Channel;
use tauri::{AppHandle, State};

use crate::backend::{Backend, Password};
use crate::dto::{OptionEdit, RunScopeDto, RunStart, TerminalTheme, Update};

/// Sends everything the window has to show, now and from now on.
#[tauri::command(async)]
pub fn connect(updates: Channel<Update>, backend: State<Backend>) {
    backend.connect(updates);
}

#[tauri::command(async)]
pub fn check_steps(backend: State<Backend>) -> Result<(), String> {
    backend.check()
}

#[tauri::command(async)]
pub fn toggle_step(step: &str, backend: State<Backend>) -> Result<(), String> {
    let step = parsed(step)?;
    backend.change(|workspace| workspace.toggle_step(step));
    Ok(())
}

#[tauri::command(async)]
pub fn toggle_all_steps(backend: State<Backend>) {
    backend.change(|workspace| workspace.toggle_all_steps());
}

#[tauri::command(async)]
pub fn switch_track(step: &str, backend: State<Backend>) -> Result<(), String> {
    let step = parsed(step)?;
    backend.change(|workspace| workspace.switch_track(step))
}

#[tauri::command(async)]
pub fn change_option(
    option: &str,
    edit: OptionEdit,
    backend: State<Backend>,
) -> Result<(), String> {
    backend.change_option(option, edit)
}

#[tauri::command(async)]
pub fn terminal_themes() -> Vec<TerminalTheme> {
    PALETTES.into_iter().map(TerminalTheme::from).collect()
}

#[tauri::command(async)]
pub fn request_run(scope: RunScopeDto, backend: State<Backend>) -> Result<RunStart, String> {
    backend.request_run(scope.into())
}

/// Starts the run that waits for the password.
#[tauri::command(async)]
pub fn confirm_password(password: Password, backend: State<Backend>) -> Result<(), String> {
    backend.confirm_password(&password)
}

#[tauri::command(async)]
pub fn cancel_run(backend: State<Backend>) {
    backend.change(|workspace| workspace.cancel_run());
}

#[tauri::command(async)]
pub fn back_to_plan(backend: State<Backend>) {
    backend.back_to_plan();
}

#[tauri::command(async)]
pub fn open_log(backend: State<Backend>) -> Result<(), String> {
    backend.open_log()
}

#[tauri::command(async)]
pub fn restart_windows(backend: State<Backend>) -> Result<(), String> {
    backend.restart_windows()
}

#[tauri::command(async)]
pub fn postpone_restart(backend: State<Backend>) {
    backend.change(|workspace| workspace.postpone_restart());
}

/// Ends the app at once, also in the middle of a run.
#[tauri::command(async)]
pub fn quit(app: AppHandle) {
    app.exit(0);
}

fn parsed(step: &str) -> Result<Step, String> {
    step.parse()
        .map_err(|unknown: devsetup::UnknownStep| unknown.to_string())
}
