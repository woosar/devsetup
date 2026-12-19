use crate::output::Event;
use crate::runner::{Listing, Outcome};
use crate::tui::app::check_request::CheckId;

/// Everything the worker threads report to the screen. What comes from a check says from which
/// one, so a superseded check is ignored.
#[derive(Debug)]
pub enum AppEvent {
    Listed {
        id: CheckId,
        result: Result<Listing, String>,
    },
    Check {
        id: CheckId,
        event: Event,
    },
    Checked {
        id: CheckId,
        result: Result<Outcome, String>,
    },
    Run(Event),
    RunDone(Result<Outcome, String>),
}
