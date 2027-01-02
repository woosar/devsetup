use devsetup::{ActiveRun, CancelToken, RunMode, StepReport};
use serde::Serialize;

use crate::dto::run_step_dto::RunStepDto;

/// A run that goes on.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RunDto {
    dry_run: bool,
    steps: Vec<RunStepDto>,
    done: usize,
    /// The step that runs now.
    current: Option<&'static str>,
    elapsed_ms: u64,
    /// The user asked it to stop after the current step.
    cancelling: bool,
}

impl RunDto {
    #[must_use]
    pub fn new(run: &ActiveRun, mode: RunMode, cancel: &CancelToken) -> Self {
        Self {
            dry_run: mode == RunMode::DryRun,
            steps: (0..run.step_count())
                .map(|index| RunStepDto::active(run, index))
                .collect(),
            done: run.done_count(),
            current: run.current().map(StepReport::id).map(devsetup::Step::id),
            elapsed_ms: run.elapsed().as_millis() as u64,
            cancelling: cancel.is_cancelled(),
        }
    }
}
