use devsetup::{RESTART_DELAY_SECONDS, RunMode, Step, Tone};
use serde::Serialize;

use crate::dto::run_step_dto::RunStepDto;
use crate::workspace::{Ending, RestartQuestion, Results};

/// A run that ended.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResultsDto {
    dry_run: bool,
    steps: Vec<RunStepDto>,
    counts: ResultCounts,
    elapsed_ms: u64,
    exit_code: i32,
    /// Why devsetup could not run at all.
    error: Option<String>,
    cancelled: bool,
    can_retry: bool,
    /// What to do before the changes work, such as opening a new terminal.
    follow_ups: Vec<String>,
    log: Option<String>,
    restart: RestartDto,
    /// How long Windows waits before a restart.
    restart_delay_seconds: &'static str,
}

/// How many tools came to what.
#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
struct ResultCounts {
    changed: usize,
    failed: usize,
    current: usize,
    skipped: usize,
}

#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
enum RestartDto {
    Open,
    Scheduled,
    Settled,
}

impl From<&Results> for ResultsDto {
    fn from(results: &Results) -> Self {
        let run = results.run();
        let missed = results.missed().into_iter().map(Step::id);
        Self {
            dry_run: results.mode() == RunMode::DryRun,
            steps: run
                .reports()
                .iter()
                .map(RunStepDto::reported)
                .chain(missed.map(RunStepDto::missed))
                .collect(),
            counts: ResultCounts {
                changed: run.count(&[Tone::Changed, Tone::Update, Tone::Install]),
                failed: run.count(&[Tone::Fail]),
                current: run.count(&[Tone::Ok]),
                skipped: run.count(&[Tone::Dim]),
            },
            elapsed_ms: run.elapsed().as_millis() as u64,
            exit_code: run.exit_code(),
            error: run.error().map(str::to_string),
            cancelled: results.ending() == Ending::Cancelled,
            can_retry: !run.failed_steps().is_empty(),
            follow_ups: run.notes(),
            log: run.log().map(|log| log.display().to_string()),
            restart: match results.restart() {
                RestartQuestion::Open => RestartDto::Open,
                RestartQuestion::Scheduled => RestartDto::Scheduled,
                RestartQuestion::Settled => RestartDto::Settled,
            },
            restart_delay_seconds: RESTART_DELAY_SECONDS,
        }
    }
}
