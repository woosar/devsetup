mod terminals;
// The folder is named after the step it is about.
#[allow(clippy::module_inception)]
mod theme;
mod windows;

pub use theme::{label, run};
