use devsetup::{ActiveRun, OutputLine, StepReport, StepState};
use serde::Serialize;

use crate::dto::record_dto::RecordDto;
use crate::dto::tone_dto::ToneDto;

/// A step of a run, while it goes on and in its results.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RunStepDto {
    id: &'static str,
    state: RunStepState,
    installed: String,
    latest: String,
    /// What the step came to; the last line it printed while it runs.
    action: String,
    tone: ToneDto,
    records: Vec<RecordDto>,
    /// The lines that say what went wrong.
    failures: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
enum RunStepState {
    Queued,
    Running,
    Done,
    Failed,
    /// The run ended before its turn.
    Missed,
}

impl RunStepDto {
    /// The step at `index` of a run that goes on.
    #[must_use]
    pub fn active(run: &ActiveRun, index: usize) -> Self {
        let id = run.step_name(index);
        match (run.reports().get(index), run.step_state(index)) {
            (Some(report), StepState::Running) => Self {
                state: RunStepState::Running,
                action: report
                    .lines()
                    .last()
                    .map_or("starting…", OutputLine::text)
                    .to_string(),
                tone: ToneDto::Running,
                ..Self::reported(report)
            },
            (Some(report), StepState::Queued | StepState::Done | StepState::Failed) => {
                Self::reported(report)
            }
            (None, _) => Self::without_report(id, RunStepState::Queued, "queued"),
        }
    }

    /// A step that is through.
    #[must_use]
    pub fn reported(report: &StepReport) -> Self {
        let row = report.row();
        Self {
            id: report.id().id(),
            state: if report.failed() {
                RunStepState::Failed
            } else {
                RunStepState::Done
            },
            installed: row.installed().to_string(),
            latest: row.latest().to_string(),
            action: row.action().to_string(),
            tone: row.tone().into(),
            records: report.records().iter().map(RecordDto::from).collect(),
            failures: report
                .failures()
                .map(|line| line.text().to_string())
                .collect(),
        }
    }

    /// A step the run never got to.
    #[must_use]
    pub fn missed(id: &'static str) -> Self {
        Self::without_report(id, RunStepState::Missed, "not run")
    }

    fn without_report(id: &'static str, state: RunStepState, action: &str) -> Self {
        Self {
            id,
            state,
            installed: String::new(),
            latest: String::new(),
            action: action.into(),
            tone: ToneDto::Dim,
            records: Vec::new(),
            failures: Vec::new(),
        }
    }
}
