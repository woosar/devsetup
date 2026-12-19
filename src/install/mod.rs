//! The flows steps share, as methods on `Context`: installing system packages, checking out
//! git repositories, and writing config files.

mod config_files;
mod git_checkout;
mod omz_plugins;
mod system_package;
mod system_packages;
mod user_path;
