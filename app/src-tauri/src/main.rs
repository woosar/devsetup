//! The desktop app. The modules only use the ones after them: `app` wires everything and
//! starts it, `commands` are what the window can ask for, `backend` does the work on other
//! threads and tells the window about it, `dto` is what crosses over to the window, and
//! `workspace` is the state. What the steps, options and results mean is in the `devsetup`
//! library.

// Without this, Windows opens a console next to the window.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod backend;
mod commands;
mod dto;
mod workspace;

fn main() -> tauri::Result<()> {
    app::run()
}
