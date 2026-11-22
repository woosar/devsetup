use std::collections::BTreeSet;

use crate::data_structures::{Listing, StepInfo};
use crate::tui::data_structures::{Outcome, StepReport, Tone};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ScanState {
    /// No check has run since the steps were listed or the last run changed things.
    Idle,
    Scanning,
    Ready,
    Failed(String),
}

/// The steps, what the last dry run said about each, which ones the user switched off and
/// which ones follow prereleases.
#[derive(Debug)]
pub struct Plan {
    pub listing: Option<Listing>,
    pub reports: Vec<StepReport>,
    pub deselected: BTreeSet<String>,
    pub prerelease: BTreeSet<String>,
    pub scan: ScanState,
}

const SKIP_FLAG: &str = "--skip";
const PRERELEASE_FLAG: &str = "--prerelease";
const DESELECTED: &str = "skip (deselected)";

impl Plan {
    pub fn new() -> Self {
        Self {
            listing: None,
            reports: Vec::new(),
            deselected: BTreeSet::new(),
            prerelease: BTreeSet::new(),
            scan: ScanState::Idle,
        }
    }

    pub fn steps(&self) -> &[StepInfo] {
        self.listing
            .as_ref()
            .map(|listing| listing.steps.as_slice())
            .unwrap_or_default()
    }

    pub fn platform(&self) -> Option<&str> {
        self.listing
            .as_ref()
            .map(|listing| listing.platform.as_str())
    }

    pub fn report(&self, step: &StepInfo) -> Option<&StepReport> {
        self.reports.iter().find(|report| report.id == step.id)
    }

    pub fn selected(&self, step: &StepInfo) -> bool {
        step.runs && !self.deselected.contains(&step.id)
    }

    pub fn selected_ids(&self) -> Vec<String> {
        self.steps()
            .iter()
            .filter(|step| self.selected(step))
            .map(|step| step.id.clone())
            .collect()
    }

    pub fn toggle(&mut self, id: &str) {
        if !self.deselected.remove(id) {
            self.deselected.insert(id.to_string());
        }
    }

    pub fn set_all(&mut self, selected: bool) {
        self.deselected.clear();
        if !selected {
            self.deselected = self.steps().iter().map(|step| step.id.clone()).collect();
        }
    }

    pub fn prerelease(&self, step: &StepInfo) -> bool {
        step.offers_prerelease && self.prerelease.contains(&step.id)
    }

    /// Flips the step between its stable and prerelease track; `false` when it has none.
    pub fn toggle_prerelease(&mut self, step: &StepInfo) -> bool {
        if !step.offers_prerelease {
            return false;
        }
        if !self.prerelease.remove(&step.id) {
            self.prerelease.insert(step.id.clone());
        }
        true
    }

    /// `--prerelease a,b` for the steps that follow prereleases. The check needs it too:
    /// it changes what "latest" means.
    pub fn prerelease_args(&self) -> Vec<String> {
        let ids: Vec<&str> = self.prerelease.iter().map(String::as_str).collect();
        if ids.is_empty() {
            return Vec::new();
        }
        vec![PRERELEASE_FLAG.into(), ids.join(",")]
    }

    /// `--skip a,b` for the steps the user switched off.
    pub fn selection_args(&self) -> Vec<String> {
        let skipped: Vec<&str> = self
            .steps()
            .iter()
            .filter(|step| step.runs && !self.selected(step))
            .map(|step| step.id.as_str())
            .collect();
        if skipped.is_empty() {
            return Vec::new();
        }
        vec![SKIP_FLAG.into(), skipped.join(",")]
    }

    pub fn outcome(&self, step: &StepInfo) -> Outcome {
        if !step.runs {
            return Outcome::note("off with these options", Tone::Dim);
        }
        let report = self.report(step).map(StepReport::outcome);
        match (report, self.selected(step), &self.scan) {
            (Some(outcome), true, _) => outcome,
            (Some(outcome), false, _) => Outcome {
                action: DESELECTED.into(),
                tone: Tone::Dim,
                ..outcome
            },
            (None, false, _) => Outcome::note(DESELECTED, Tone::Dim),
            (None, _, ScanState::Scanning) => Outcome::note("checking…", Tone::Running),
            (None, _, ScanState::Idle) => Outcome::note("not checked — r checks", Tone::Dim),
            (None, _, _) => Outcome::note("not reported", Tone::Dim),
        }
    }
}
