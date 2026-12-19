mod app_data;
mod console;
mod jsonc;
mod settings;
mod terminal;

pub use console::console_colors;
pub use terminal::{install_windows_terminal, windows_terminal, windows_terminal_from_wsl};
