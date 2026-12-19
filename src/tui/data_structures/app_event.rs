use crate::output::Event;
use crate::runner::{Listing, Outcome};

/// Everything the worker thread reports to the screen. Scan events carry the scan they
/// belong to, so a superseded scan is ignored.
#[derive(Debug)]
pub enum AppEvent {
    Listed {
        generation: u64,
        result: Result<Listing, String>,
    },
    Scan {
        generation: u64,
        event: Event,
    },
    Scanned {
        generation: u64,
        result: Result<Outcome, String>,
    },
    Run(Event),
    RunDone(Result<Outcome, String>),
}
