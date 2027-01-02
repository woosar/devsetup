//! What the windows can ask for, each with one wrapper in `app/src/lib/invocations.ts`. They
//! are `async` so that none of them runs on the thread that draws the window. An error is a
//! sentence for the user.

use devsetup::{PALETTES, Step};
use tauri::ipc::{Channel, InvokeResponseBody};
use tauri::{AppHandle, State};

use crate::backend::{Backend, Password};
use crate::desktop::{Popup, autostart, main_window};
use crate::dto::{
    AppSettingsDto, AutostartDto, IfBusy, OptionEdit, OverviewDto, RunScopeDto, RunStart,
    TerminalAnswer, TerminalJobDto, TerminalTheme, Update,
};
use crate::terminal::TerminalSize;
use crate::tracking::UnknownInterval;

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

/// Drops the run that waits for the password.
#[tauri::command(async)]
pub fn refuse_password(backend: State<Backend>) {
    backend.refuse_password();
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

/// Starts the plan or a shell in the terminal.
#[tauri::command(async)]
pub fn open_terminal(
    job: TerminalJobDto,
    if_busy: IfBusy,
    backend: State<Backend>,
) -> Result<TerminalAnswer, String> {
    backend.open_terminal(job, if_busy)
}

#[tauri::command(async)]
pub fn close_terminal(if_busy: IfBusy, backend: State<Backend>) -> TerminalAnswer {
    backend.close_terminal(if_busy)
}

/// Sends what the terminal prints, so far and from now on, as raw bytes.
#[tauri::command(async)]
pub fn connect_terminal(
    output: Channel<InvokeResponseBody>,
    columns: u16,
    rows: u16,
    backend: State<Backend>,
) {
    backend.connect_terminal(output, TerminalSize::new(columns, rows));
}

#[tauri::command(async)]
pub fn resize_terminal(columns: u16, rows: u16, backend: State<Backend>) {
    backend.resize_terminal(TerminalSize::new(columns, rows));
}

#[tauri::command(async)]
pub fn type_in_terminal(text: String, backend: State<Backend>) {
    backend.type_in_terminal(text);
}

/// The window drew this many bytes more, so the program may print on.
#[tauri::command(async)]
pub fn terminal_drawn(bytes: usize, backend: State<Backend>) {
    backend.terminal_drawn(bytes);
}

/// Ends the app, unless the window has to ask first.
#[tauri::command(async)]
pub fn request_quit(app: AppHandle, backend: State<Backend>) {
    if !backend.asks_before_closing() {
        app.exit(0);
    }
}

/// Ends the app at once, also in the middle of a run.
#[tauri::command(async)]
pub fn quit(app: AppHandle) {
    app.exit(0);
}

#[tauri::command(async)]
pub fn app_settings(app: AppHandle, backend: State<Backend>) -> Result<AppSettingsDto, String> {
    Ok(AppSettingsDto::new(
        backend.check_interval(),
        autostart::state(&app)?,
    ))
}

#[tauri::command(async)]
pub fn set_check_interval(interval: &str, backend: State<Backend>) -> Result<(), String> {
    let interval = interval
        .parse()
        .map_err(|unknown: UnknownInterval| unknown.to_string())?;
    backend.set_check_interval(interval)
}

#[tauri::command(async)]
pub fn set_autostart(autostart: AutostartDto, app: AppHandle) -> Result<(), String> {
    autostart::set(&app, autostart)
}

/// Sends the popup of the tray icon what it has to show, now and from now on.
#[tauri::command(async)]
pub fn connect_popup(overviews: Channel<OverviewDto>, popup: State<Popup>) {
    popup.connect(overviews);
}

/// Opens the window from the popup.
#[tauri::command(async)]
pub fn open_window(app: AppHandle) {
    main_window::open(&app);
}

/// Updates the selected steps that have an update, in the window.
#[tauri::command(async)]
pub fn update_tools(app: AppHandle, backend: State<Backend>) {
    main_window::open(&app);
    backend.update_from_tray();
}

fn parsed(step: &str) -> Result<Step, String> {
    step.parse()
        .map_err(|unknown: devsetup::UnknownStep| unknown.to_string())
}
