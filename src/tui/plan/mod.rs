//! What a run would do: the steps, what the last check said, and what the user chose.

mod check_state;
// The folder is named after the type it is about.
#[allow(clippy::module_inception)]
mod plan;

pub use check_state::{CheckState, Freshness};
pub use plan::{Plan, StepChoice};
