//! The app's own files in `~/.config/devsetup`. Their shape is a contract with later versions,
//! so they have types of their own. The state knows nothing about them.

mod known_tools_file;
mod settings_file;
mod store;

pub use store::Store;
