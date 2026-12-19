use std::time::{Duration, Instant};

use crate::options::RunMode;
use crate::output::Event;
use crate::runner::{CancelToken, Outcome};
use crate::step::Step;
use crate::tui::report::{StepReport, StepReports};
use crate::tui::run::finished_run::FinishedRun;
use crate::tui::run::log_view::LogView;
use crate::tui::run::run_steps::RunSteps;

/// A run that is still going.
#[derive(Debug)]
pub struct ActiveRun {
    steps: RunSteps,
    mode: RunMode,
    started: Instant,
    cancel: CancelToken,
    log: LogView,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StepState {
    Queued,
    Running,
    Done,
    Failed,
}

impl ActiveRun {
    /// `cancel` stops the run before its next step.
    #[must_use]
    pub fn new(expected: Vec<Step>, mode: RunMode, cancel: CancelToken) -> Self {
        Self {
            steps: RunSteps::new(expected),
            mode,
            started: Instant::now(),
            cancel,
            log: LogView::default(),
        }
    }

    pub fn absorb(&mut self, event: Event) {
        self.steps.absorb(event);
    }

    /// Stops after the current step.
    pub fn cancel(&self) {
        self.cancel.cancel();
    }

    #[must_use]
    pub fn finish(self, result: Result<Outcome, String>) -> FinishedRun {
        FinishedRun::new(self.steps, self.mode, self.started.elapsed(), result)
    }

    #[must_use]
    pub fn log(&self) -> &LogView {
        &self.log
    }

    pub fn log_mut(&mut self) -> &mut LogView {
        &mut self.log
    }

    #[must_use]
    pub fn elapsed(&self) -> Duration {
        self.started.elapsed()
    }

    #[must_use]
    pub fn reports(&self) -> &StepReports {
        self.steps.reports()
    }

    /// The step that runs now.
    #[must_use]
    pub fn current(&self) -> Option<&StepReport> {
        self.reports().last()
    }

    #[must_use]
    pub fn step_count(&self) -> usize {
        self.steps.count()
    }

    #[must_use]
    pub fn step_name(&self, index: usize) -> &'static str {
        self.steps.name(index)
    }

    #[must_use]
    pub fn step_state(&self, index: usize) -> StepState {
        match self.reports().get(index) {
            None => StepState::Queued,
            Some(_) if index + 1 == self.reports().len() => StepState::Running,
            Some(report) if report.failed() => StepState::Failed,
            Some(_) => StepState::Done,
        }
    }

    /// How many steps are through: every one that reported, except the current one.
    #[must_use]
    pub fn done_count(&self) -> usize {
        self.reports().len().saturating_sub(1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::output::LineKind;

    #[test]
    fn only_the_last_reported_step_is_running() {
        let expected = vec![Step::Git, Step::Uv, Step::Rust];
        let mut run = ActiveRun::new(expected, RunMode::Apply, CancelToken::new());
        for id in [Step::Git, Step::Uv] {
            run.absorb(Event::Step {
                id,
                label: id.to_string(),
                total: 3,
            });
            run.absorb(Event::Line {
                kind: LineKind::Fail,
                text: "failed".into(),
            });
        }
        let states: Vec<StepState> = (0..3).map(|index| run.step_state(index)).collect();
        assert_eq!(
            states,
            [StepState::Failed, StepState::Running, StepState::Queued]
        );
        assert_eq!((run.done_count(), run.step_count()), (1, 3));
        assert_eq!(run.step_name(2), "rust");
    }
}
