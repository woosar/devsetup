//! Does the work on threads of its own, keeps the state, and tells the window about it.

// The folder is named after the type it is about.
#[allow(clippy::module_inception)]
mod backend;
mod batches;
mod sudo;
mod updates;

pub use backend::Backend;
pub use sudo::Password;
