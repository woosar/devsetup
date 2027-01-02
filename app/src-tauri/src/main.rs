//! The desktop app. The modules only use the ones after them: `app` wires everything and
//! starts it, `commands` are what the windows can ask for, `desktop` is the tray and everything
//! else around the window, `backend` does the work on other threads and tells both about it,
//! `dto` is what crosses over to the windows, `storage` keeps files between two starts,
//! `terminal` runs a program in the window, `workspace` is the state of the window, and
//! `tracking` is what is known about the tools.
//! What the steps, options and results mean is in the `devsetup` library.

// Without this, Windows opens a console next to the window.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod backend;
mod commands;
mod desktop;
mod dto;
mod storage;
mod terminal;
mod tracking;
mod workspace;

fn main() -> tauri::Result<()> {
    app::run()
}
