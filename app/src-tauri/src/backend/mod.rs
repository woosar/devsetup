//! Does the work on threads of its own, keeps the state, and tells the window and the tray
//! about it.

// The folder is named after the type it is about.
#[allow(clippy::module_inception)]
mod backend;
mod batches;
mod signals;
mod sudo;
mod updates;

pub use backend::{Backend, Opening};
pub use signals::Signal;
pub use sudo::Password;
