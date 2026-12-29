use std::path::Path;
use std::time::Duration;

use crate::options::RunMode;
use crate::output::Record;
use crate::runner::Outcome;
use crate::setup::report::{StepReport, StepReports};
use crate::setup::run::filter::Filter;
use crate::setup::run::run_steps::RunSteps;
use crate::setup::tone::Tone;
use crate::step::Step;

/// A run that ended, with its results.
#[derive(Debug, Clone)]
pub struct FinishedRun {
    steps: RunSteps,
    mode: RunMode,
    elapsed: Duration,
    /// The error is why devsetup could not run at all.
    result: Result<Outcome, String>,
}

/// One row of the summary table.
#[derive(Debug, Clone, Copy)]
pub struct SummaryRow<'a> {
    report: &'a StepReport,
    record: &'a Record,
}

impl SummaryRow<'_> {
    #[must_use]
    pub fn report(&self) -> &StepReport {
        self.report
    }

    #[must_use]
    pub fn record(&self) -> &Record {
        self.record
    }
}

impl FinishedRun {
    #[must_use]
    pub fn new(
        steps: RunSteps,
        mode: RunMode,
        elapsed: Duration,
        result: Result<Outcome, String>,
    ) -> Self {
        Self {
            steps,
            mode,
            elapsed,
            result,
        }
    }

    /// What each step that ran reported, also those without a result.
    #[must_use]
    pub fn reports(&self) -> &StepReports {
        self.steps.reports()
    }

    #[must_use]
    pub fn elapsed(&self) -> Duration {
        self.elapsed
    }

    #[must_use]
    pub fn exit_code(&self) -> i32 {
        self.result.as_ref().map_or(1, Outcome::code)
    }

    #[must_use]
    pub fn log(&self) -> Option<&Path> {
        self.result.as_ref().ok()?.log()
    }

    /// Why devsetup could not run at all.
    #[must_use]
    pub fn error(&self) -> Option<&str> {
        self.result.as_ref().err().map(String::as_str)
    }

    #[must_use]
    pub fn failed_steps(&self) -> Vec<Step> {
        self.steps
            .reports()
            .iter()
            .filter(|report| report.failed())
            .map(StepReport::id)
            .collect()
    }

    fn records(&self) -> impl Iterator<Item = &Record> {
        self.steps.reports().records().map(|(_, record)| record)
    }

    /// How many results have one of these tones.
    #[must_use]
    pub fn count(&self, tones: &[Tone]) -> usize {
        self.records()
            .filter(|record| tones.contains(&record.tone()))
            .count()
    }

    #[must_use]
    pub fn needs_restart(&self) -> bool {
        self.mode == RunMode::Apply && self.records().any(Record::needs_reboot)
    }

    /// Whether the run changed the machine.
    #[must_use]
    pub fn changed(&self) -> bool {
        self.mode == RunMode::Apply && self.records().any(|record| record.status().changes())
    }

    #[must_use]
    pub fn rows(&self, filter: Filter) -> Vec<SummaryRow<'_>> {
        self.steps
            .reports()
            .records()
            .filter(|(_, record)| filter.keeps(record))
            .map(|(report, record)| SummaryRow { report, record })
            .collect()
    }

    /// Follow-ups the steps asked for: new shells and reboots.
    #[must_use]
    pub fn notes(&self) -> Vec<String> {
        self.records()
            .filter(|record| record.needs_new_shell())
            .map(|record| format!("{}: {}", record.tool(), record.detail()))
            .collect()
    }
}
