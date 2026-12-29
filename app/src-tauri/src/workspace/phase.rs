use devsetup::{ActiveRun, CancelToken, RunMode, Step};

use crate::workspace::results::Results;

/// What the window is busy with.
#[derive(Debug, Default)]
pub enum Phase {
    #[default]
    Planning,
    Running {
        run: ActiveRun,
        /// Stops the run before its next step.
        cancel: CancelToken,
        /// What the options said when it started.
        mode: RunMode,
        expected: Vec<Step>,
    },
    Finished(Results),
}
