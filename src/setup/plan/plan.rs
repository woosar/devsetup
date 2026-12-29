use std::collections::BTreeSet;

use crate::options::Track;
use crate::output::Event;
use crate::runner::{Listing, StepInfo};
use crate::setup::plan::check_state::{CheckState, Freshness};
use crate::setup::report::{StepReport, StepReports, StepRow};
use crate::setup::tone::Tone;
use crate::step::Step;

/// The steps, what the last check said about each, which ones the user switched off and
/// which ones follow prereleases.
#[derive(Debug, Clone, Default)]
pub struct Plan {
    listing: Option<Listing>,
    reports: StepReports,
    deselected: BTreeSet<Step>,
    prerelease: BTreeSet<Step>,
    check: CheckState,
    freshness: Freshness,
}

/// Whether a step is going to run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StepChoice {
    Selected,
    Deselected,
    /// The options leave it out, so the user can't choose.
    Off,
}

const SKIP_FLAG: &str = "--skip";
const PRERELEASE_FLAG: &str = "--prerelease";
const DESELECTED: &str = "skip (deselected)";

// the check
impl Plan {
    #[must_use]
    pub fn check(&self) -> &CheckState {
        &self.check
    }

    #[must_use]
    pub fn freshness(&self) -> Freshness {
        self.freshness
    }

    #[must_use]
    pub fn is_checking(&self) -> bool {
        self.check == CheckState::Checking
    }

    /// Forgets the last check: the steps are listed again, or a run changed the machine.
    pub fn forget_check(&mut self) {
        self.reset_check(CheckState::NotChecked);
    }

    pub fn start_check(&mut self) {
        self.reset_check(CheckState::Checking);
    }

    fn reset_check(&mut self, check: CheckState) {
        self.reports = StepReports::default();
        self.freshness = Freshness::Current;
        self.check = check;
    }

    pub fn options_changed(&mut self) {
        self.freshness = Freshness::OptionsChanged;
    }

    pub fn listed(&mut self, result: Result<Listing, String>) {
        match result {
            Ok(listing) => self.listing = Some(listing),
            Err(err) => self.check = CheckState::Failed(err),
        }
    }

    pub fn check_reported(&mut self, event: Event) {
        self.reports.absorb(event);
    }

    pub fn check_ended(&mut self, result: Result<(), String>) {
        self.check = match result {
            Ok(()) => CheckState::Done,
            Err(err) => CheckState::Failed(err),
        };
    }
}

// the steps
impl Plan {
    #[must_use]
    pub fn steps(&self) -> &[StepInfo] {
        self.listing
            .as_ref()
            .map(Listing::steps)
            .unwrap_or_default()
    }

    #[must_use]
    pub fn platform(&self) -> Option<&str> {
        self.listing.as_ref().map(Listing::platform)
    }

    #[must_use]
    pub fn report(&self, step: &StepInfo) -> Option<&StepReport> {
        self.reports.of(step.id())
    }

    #[must_use]
    pub fn choice(&self, step: &StepInfo) -> StepChoice {
        if !step.runs() {
            StepChoice::Off
        } else if self.deselected.contains(&step.id()) {
            StepChoice::Deselected
        } else {
            StepChoice::Selected
        }
    }

    fn chosen(&self, choice: StepChoice) -> impl Iterator<Item = &StepInfo> {
        self.steps()
            .iter()
            .filter(move |step| self.choice(step) == choice)
    }

    /// The steps that are going to run.
    #[must_use]
    pub fn selected(&self) -> Vec<Step> {
        self.chosen(StepChoice::Selected)
            .map(StepInfo::id)
            .collect()
    }

    /// How many of the steps that are going to run have a row in `tone`.
    #[must_use]
    pub fn count(&self, tone: Tone) -> usize {
        self.chosen(StepChoice::Selected)
            .filter(|step| self.row(step).tone() == tone)
            .count()
    }

    pub fn toggle(&mut self, step: Step) {
        if !self.deselected.remove(&step) {
            self.deselected.insert(step);
        }
    }

    /// Switches everything off, or everything on if nothing is selected.
    pub fn toggle_all(&mut self) {
        self.deselected = if self.selected().is_empty() {
            BTreeSet::new()
        } else {
            self.steps().iter().map(StepInfo::id).collect()
        };
    }

    #[must_use]
    pub fn track(&self, step: &StepInfo) -> Track {
        if step.offers_prerelease() && self.prerelease.contains(&step.id()) {
            Track::Prerelease
        } else {
            Track::Stable
        }
    }

    /// Moves the step to its other track and returns that one; `None` if it only has one.
    pub fn switch_track(&mut self, step: &StepInfo) -> Option<Track> {
        if !step.offers_prerelease() {
            return None;
        }
        if !self.prerelease.remove(&step.id()) {
            self.prerelease.insert(step.id());
        }
        self.options_changed();
        Some(self.track(step))
    }

    /// `--prerelease a,b` for the steps that follow prereleases. The check needs it too:
    /// it changes what "latest" means.
    #[must_use]
    pub fn prerelease_args(&self) -> Vec<String> {
        step_args(PRERELEASE_FLAG, self.prerelease.iter().copied().collect())
    }

    /// `--skip a,b` for the steps the user switched off.
    #[must_use]
    pub fn selection_args(&self) -> Vec<String> {
        let skipped = self.chosen(StepChoice::Deselected).map(StepInfo::id);
        step_args(SKIP_FLAG, skipped.collect())
    }

    /// How the plan shows the step.
    #[must_use]
    pub fn row(&self, step: &StepInfo) -> StepRow {
        let reported = self.report(step).map(StepReport::row);
        match (self.choice(step), reported) {
            (StepChoice::Off, _) => StepRow::note("off with these options", Tone::Dim),
            (StepChoice::Selected, Some(row)) => row,
            (StepChoice::Selected, None) => self.row_without_report(),
            (StepChoice::Deselected, Some(row)) => row.set_aside(DESELECTED),
            (StepChoice::Deselected, None) => StepRow::note(DESELECTED, Tone::Dim),
        }
    }

    fn row_without_report(&self) -> StepRow {
        match self.check {
            CheckState::NotChecked => StepRow::note("not checked — r checks", Tone::Dim),
            CheckState::Checking => StepRow::note("checking…", Tone::Running),
            CheckState::Done | CheckState::Failed(_) => StepRow::note("not reported", Tone::Dim),
        }
    }
}

/// `flag` with the ids of `steps`; nothing without any.
#[must_use]
fn step_args(flag: &str, steps: Vec<Step>) -> Vec<String> {
    if steps.is_empty() {
        return Vec::new();
    }
    vec![flag.into(), Step::join_ids(&steps, ",")]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn listed() -> Plan {
        let mut plan = Plan::default();
        plan.listed(Ok(Listing::sample()));
        plan
    }

    #[test]
    fn steps_that_the_options_leave_out_are_never_selected() {
        let mut plan = listed();
        assert_eq!(
            plan.selected(),
            [Step::Git, Step::Rust, Step::DotNet, Step::Node, Step::Wsl]
        );
        plan.toggle_all();
        assert!(plan.selected().is_empty());
        plan.toggle_all();
        assert_eq!(plan.selected().len(), 5);
        assert!(plan.selection_args().is_empty());
    }

    #[test]
    fn choices_become_arguments() {
        let mut plan = listed();
        plan.toggle(Step::Git);
        plan.toggle(Step::SystemUpgrade);
        assert_eq!(plan.selection_args(), ["--skip", "git"]);
        let rust = plan.steps()[2].clone();
        assert_eq!(plan.switch_track(&rust), Some(Track::Prerelease));
        assert_eq!(plan.prerelease_args(), ["--prerelease", "rust"]);
        let git = plan.steps()[1].clone();
        assert_eq!(plan.switch_track(&git), None);
    }
}
