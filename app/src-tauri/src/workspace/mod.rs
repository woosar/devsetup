//! The state of the app: the plan and its options, the run, and its results. Nothing in here
//! starts anything; it says what to start, and `backend` does it.

mod check_request;
mod option_place;
mod phase;
mod results;
mod run_request;
mod terminal_run;
// The folder is named after the type it is about.
#[allow(clippy::module_inception)]
mod workspace;

pub use check_request::CheckRequest;
pub use option_place::OptionPlace;
pub use phase::Phase;
pub use results::{Ending, RestartQuestion, Results};
pub use run_request::{RunRequest, RunScope};
pub use terminal_run::TerminalRun;
pub use workspace::{Support, Workspace};
