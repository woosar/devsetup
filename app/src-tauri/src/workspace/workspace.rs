use devsetup::{
    ActiveRun, CancelToken, Event, Listing, OptionScope, Outcome, Palette, Plan, Purpose, RunMode,
    RunOption, RunOptions, Session, Step, StepInfo,
};

use crate::workspace::check_request::{CheckId, CheckRequest};
use crate::workspace::phase::Phase;
use crate::workspace::results::{Ending, RestartQuestion, Results};
use crate::workspace::run_request::{RunRequest, RunScope};
use crate::workspace::terminal_run::TerminalRun;

const ONLY_FLAG: &str = "--only";
const DRY_RUN_FLAG: &str = "--dry-run";
/// Without it, a plan without options would open the text screen.
const PLAIN_FLAG: &str = "--plain";

/// Everything the window shows, and what the user chose.
#[derive(Debug)]
pub struct Workspace {
    session: Session,
    support: Support,
    plan: Plan,
    options: RunOptions,
    phase: Phase,
    terminal_run: TerminalRun,
    /// The latest listing; answers of earlier ones are ignored.
    listing: CheckId,
    /// The latest check; what earlier ones report is ignored.
    check: CheckId,
}

/// Whether devsetup has steps for this system.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Support {
    Supported,
    /// With the reason.
    Unsupported(String),
}

impl Workspace {
    /// `saved_theme` is the one the last run applied.
    #[must_use]
    pub fn new(session: Session, support: Support, saved_theme: Option<&Palette>) -> Self {
        Self {
            session,
            support,
            plan: Plan::default(),
            options: RunOptions::new(saved_theme),
            phase: Phase::default(),
            terminal_run: TerminalRun::default(),
            listing: CheckId::default(),
            check: CheckId::default(),
        }
    }

    #[must_use]
    pub fn session(&self) -> Session {
        self.session
    }

    /// The start after the restart reached an app that was open already.
    pub fn resume(&mut self) {
        self.session = Session::Resumed;
    }

    #[must_use]
    pub fn support(&self) -> &Support {
        &self.support
    }

    #[must_use]
    pub fn plan(&self) -> &Plan {
        &self.plan
    }

    #[must_use]
    pub fn options(&self) -> &RunOptions {
        &self.options
    }

    #[must_use]
    pub fn phase(&self) -> &Phase {
        &self.phase
    }

    #[must_use]
    pub fn is_running(&self) -> bool {
        match self.phase {
            Phase::Running { .. } => true,
            Phase::Planning | Phase::Finished(_) => false,
        }
    }

    #[must_use]
    pub fn terminal_run(&self) -> TerminalRun {
        self.terminal_run
    }

    /// The options plus the switched-off steps, as the command line would spell them.
    #[must_use]
    pub fn plan_args(&self) -> Vec<String> {
        [self.run_args(), self.plan.selection_args()].concat()
    }

    /// The options for a run, whichever steps it has.
    fn run_args(&self) -> Vec<String> {
        [self.options.args(Purpose::Run), self.plan.prerelease_args()].concat()
    }

    fn check_args(&self) -> Vec<String> {
        [
            self.options.args(Purpose::Check),
            self.plan.prerelease_args(),
        ]
        .concat()
    }
}

// what the user chooses
impl Workspace {
    pub fn toggle_step(&mut self, step: Step) {
        self.plan.toggle(step);
    }

    pub fn toggle_all_steps(&mut self) {
        self.plan.toggle_all();
    }

    pub fn switch_track(&mut self, id: Step) -> Result<(), String> {
        let step: Option<StepInfo> = self
            .plan
            .steps()
            .iter()
            .find(|step| step.id() == id)
            .cloned();
        step.and_then(|step| self.plan.switch_track(&step))
            .map(drop)
            .ok_or_else(|| format!("{id} has no prerelease track"))
    }

    /// Changes the option that is spelled `spelling` with `edit`, and says what it has an
    /// effect on.
    pub fn change_option(
        &mut self,
        spelling: &str,
        edit: impl FnOnce(&mut RunOption) -> Result<(), String>,
    ) -> Result<OptionScope, String> {
        let index = self
            .options
            .iter()
            .position(|option| option.spelling() == spelling);
        let option = index
            .and_then(|index| self.options.get_mut(index))
            .ok_or_else(|| format!("unknown option {spelling}"))?;
        edit(option)?;
        let scope = option.scope();
        match scope {
            OptionScope::CheckAndRun => self.plan.options_changed(),
            OptionScope::RunOnly => {}
        }
        Ok(scope)
    }
}

// listing and checking the steps
impl Workspace {
    /// Asks for the steps again, since options decide which ones run and what they are called.
    pub fn request_listing(&mut self) -> CheckRequest {
        self.listing = self.listing.next();
        CheckRequest::new(self.listing, self.check_args())
    }

    /// One check at a time, and none during a run.
    pub fn request_check(&mut self) -> Result<CheckRequest, String> {
        self.refuse_during_terminal_run()?;
        if self.plan.is_checking() || self.is_running() {
            return Err("wait until the current check or run finishes".into());
        }
        self.plan.start_check();
        self.terminal_run = TerminalRun::None;
        self.check = self.check.next();
        Ok(CheckRequest::new(self.check, self.check_args()))
    }

    pub fn listed(&mut self, id: CheckId, result: Result<Listing, String>) {
        if id == self.listing {
            self.plan.listed(result);
        }
    }

    pub fn check_reported(&mut self, id: CheckId, event: Event) {
        if id == self.check {
            self.plan.check_reported(event);
        }
    }

    pub fn checked(&mut self, id: CheckId, result: Result<(), String>) {
        if id == self.check {
            self.plan.check_ended(result);
        }
    }
}

// the run and its results
impl Workspace {
    /// What a run would do; the error says why there can't be one now.
    pub fn request_run(&self, scope: RunScope) -> Result<RunRequest, String> {
        self.allow_run()?;
        let request = match scope {
            RunScope::Selected => {
                RunRequest::new(self.plan_args(), self.options.mode(), self.plan.selected())
            }
            RunScope::Failed => self.rerun(),
        };
        if request.expected().is_empty() {
            return Err("nothing to run".into());
        }
        Ok(request)
    }

    /// A run of `steps` only, because Update was clicked in the tray. It is a real run, also
    /// while the plan is set to a dry run.
    pub fn request_update(&self, steps: &[Step]) -> Result<RunRequest, String> {
        self.allow_run()?;
        if steps.is_empty() {
            return Err("there is nothing to update".into());
        }
        let args: Vec<String> = self
            .only_args(steps)
            .into_iter()
            .filter(|arg| arg != DRY_RUN_FLAG)
            .collect();
        Ok(RunRequest::new(args, RunMode::Apply, steps.to_vec()))
    }

    /// The options with just `steps`, whatever the plan selects.
    fn only_args(&self, steps: &[Step]) -> Vec<String> {
        let only = vec![ONLY_FLAG.into(), Step::join_ids(steps, ",")];
        [self.run_args(), only].concat()
    }

    /// One run at a time, and none during a check.
    fn allow_run(&self) -> Result<(), String> {
        self.refuse_during_terminal_run()?;
        self.refuse_while_working()
    }

    fn refuse_during_terminal_run(&self) -> Result<(), String> {
        match self.terminal_run {
            TerminalRun::Live => Err("a run is in progress in the terminal".into()),
            TerminalRun::None | TerminalRun::Ended => Ok(()),
        }
    }

    fn refuse_while_working(&self) -> Result<(), String> {
        if self.is_running() {
            return Err("a run is in progress".into());
        }
        if self.plan.is_checking() {
            return Err("wait until the check finishes".into());
        }
        Ok(())
    }

    fn rerun(&self) -> RunRequest {
        let failed = match &self.phase {
            Phase::Finished(results) => results.run().failed_steps(),
            Phase::Planning | Phase::Running { .. } => Vec::new(),
        };
        RunRequest::new(self.only_args(&failed), self.options.mode(), failed)
    }

    /// Shows the run. The caller starts it, with the returned token to stop it. Refused if
    /// something else started since the request.
    pub fn start_run(&mut self, request: &RunRequest) -> Result<CancelToken, String> {
        self.allow_run()?;
        let expected = request.expected().to_vec();
        let cancel = CancelToken::new();
        let mode = request.mode();
        self.phase = Phase::Running {
            run: ActiveRun::new(expected.clone(), mode, cancel.clone()),
            cancel: cancel.clone(),
            mode,
            expected,
        };
        Ok(cancel)
    }

    pub fn run_reported(&mut self, event: Event) {
        match &mut self.phase {
            Phase::Running { run, .. } => run.absorb(event),
            Phase::Planning | Phase::Finished(_) => {}
        }
    }

    /// Stops the run after its current step.
    pub fn cancel_run(&self) {
        match &self.phase {
            Phase::Running { cancel, .. } => cancel.cancel(),
            Phase::Planning | Phase::Finished(_) => {}
        }
    }

    pub fn run_ended(&mut self, result: Result<Outcome, String>) {
        self.phase = match std::mem::take(&mut self.phase) {
            Phase::Running {
                run,
                cancel,
                mode,
                expected,
            } => {
                let ending = if cancel.is_cancelled() {
                    Ending::Cancelled
                } else {
                    Ending::Completed
                };
                Phase::Finished(Results::new(run.finish(result), mode, expected, ending))
            }
            other @ (Phase::Planning | Phase::Finished(_)) => other,
        };
    }

    /// Leaves the results. A check after a real run is out of date, so it is forgotten and the
    /// caller starts a new one.
    pub fn back_to_plan(&mut self) -> Option<CheckRequest> {
        let mode = match &self.phase {
            Phase::Finished(results) => results.mode(),
            Phase::Planning | Phase::Running { .. } => return None,
        };
        self.phase = Phase::Planning;
        match mode {
            RunMode::Apply => self.request_check().ok(),
            RunMode::DryRun => None,
        }
    }

    pub fn postpone_restart(&mut self) {
        self.answer_restart(RestartQuestion::Settled);
    }

    pub fn restart_scheduled(&mut self) {
        self.answer_restart(RestartQuestion::Scheduled);
    }

    fn answer_restart(&mut self, answer: RestartQuestion) {
        match &mut self.phase {
            Phase::Finished(results) => results.answer_restart(answer),
            Phase::Planning | Phase::Running { .. } => {}
        }
    }
}

// the run in the terminal
impl Workspace {
    /// The arguments for a run of the plan in the terminal. One that is still in progress there
    /// doesn't matter, because the new one takes its place.
    pub fn request_terminal_run(&self) -> Result<Vec<String>, String> {
        self.refuse_while_working()?;
        if self.plan.selected().is_empty() {
            return Err("nothing to run".into());
        }
        Ok([self.plan_args(), vec![PLAIN_FLAG.into()]].concat())
    }

    /// From now on the last check is out of date, and the app starts nothing of its own.
    pub fn terminal_run_started(&mut self) {
        self.terminal_run = TerminalRun::Live;
    }

    pub fn terminal_run_ended(&mut self) {
        self.terminal_run = match self.terminal_run {
            TerminalRun::Live | TerminalRun::Ended => TerminalRun::Ended,
            TerminalRun::None => TerminalRun::None,
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::workspace::option_place::OptionPlace;

    fn step(id: Step) -> Event {
        Event::Step {
            id,
            label: id.to_string(),
            total: 2,
        }
    }

    fn workspace() -> Workspace {
        Workspace::new(Session::New, Support::Supported, None)
    }

    fn request(steps: &[Step]) -> RunRequest {
        RunRequest::new(Vec::new(), RunMode::DryRun, steps.to_vec())
    }

    #[test]
    fn a_run_waits_for_the_check() {
        let mut workspace = workspace();
        let check = workspace.request_check().unwrap();
        assert!(workspace.request_check().is_err());
        assert!(workspace.request_run(RunScope::Selected).is_err());
        assert!(workspace.start_run(&request(&[Step::Git])).is_err());
        workspace.checked(check.id(), Ok(()));
        assert!(workspace.start_run(&request(&[Step::Git])).is_ok());
    }

    #[test]
    fn there_is_one_run_at_a_time() {
        let mut workspace = workspace();
        let request = request(&[Step::Git]);
        assert!(workspace.start_run(&request).is_ok());
        assert!(workspace.start_run(&request).is_err());
        assert!(workspace.request_check().is_err());
    }

    #[test]
    fn a_cancelled_run_names_the_steps_it_missed() {
        let mut workspace = workspace();
        let cancel = workspace
            .start_run(&request(&[Step::Git, Step::Uv]))
            .unwrap();
        workspace.run_reported(step(Step::Git));
        workspace.cancel_run();
        assert!(cancel.is_cancelled());
        workspace.run_ended(Err("stopped".into()));
        match workspace.phase() {
            Phase::Finished(results) => {
                assert_eq!(results.ending(), Ending::Cancelled);
                assert_eq!(results.missed(), [Step::Uv]);
            }
            Phase::Planning | Phase::Running { .. } => panic!("the run ended"),
        }
    }

    #[test]
    fn only_a_real_run_makes_the_check_out_of_date() {
        for (mode, checks_again) in [(RunMode::DryRun, false), (RunMode::Apply, true)] {
            let mut workspace = workspace();
            let request = RunRequest::new(Vec::new(), mode, vec![Step::Git]);
            workspace.start_run(&request).unwrap();
            workspace.run_ended(Err("no".into()));
            assert_eq!(workspace.back_to_plan().is_some(), checks_again);
            assert!(!workspace.is_running());
        }
    }

    #[test]
    fn nothing_else_starts_during_a_run_in_the_terminal() {
        let mut workspace = workspace();
        workspace.terminal_run_started();
        assert!(workspace.request_check().is_err());
        assert!(workspace.start_run(&request(&[Step::Git])).is_err());
        assert!(workspace.request_update(&[Step::Git]).is_err());
        workspace.terminal_run_ended();
        assert_eq!(workspace.terminal_run(), TerminalRun::Ended);

        let check = workspace.request_check().unwrap();
        assert_eq!(workspace.terminal_run(), TerminalRun::None);
        assert!(workspace.request_terminal_run().is_err());
        workspace.checked(check.id(), Ok(()));
        // The end of a shell is no end of a run.
        workspace.terminal_run_ended();
        assert_eq!(workspace.terminal_run(), TerminalRun::None);
    }

    #[test]
    fn an_update_is_real_and_leaves_the_plan_alone() {
        let mut workspace = workspace();
        workspace
            .change_option("--dry-run", |option| {
                option.change();
                Ok(())
            })
            .unwrap();
        let before = workspace.plan_args();
        let request = workspace.request_update(&[Step::Git, Step::Uv]).unwrap();
        assert_eq!(request.args(), ["--only", "git,uv"]);
        assert_eq!(request.mode(), RunMode::Apply);
        assert_eq!(request.expected(), [Step::Git, Step::Uv]);
        assert_eq!(workspace.plan_args(), before);
        assert_eq!(before, ["--dry-run"]);
        assert!(workspace.request_update(&[]).is_err());
    }

    #[test]
    fn an_update_waits_for_the_check() {
        let mut workspace = workspace();
        workspace.request_check().unwrap();
        assert!(workspace.request_update(&[Step::Git]).is_err());
    }

    #[test]
    fn a_late_answer_of_an_earlier_listing_is_ignored() {
        let mut workspace = workspace();
        let late = workspace.request_listing();
        workspace.request_listing();
        workspace.listed(late.id(), Err("late".into()));
        assert!(!matches!(
            workspace.plan().check(),
            devsetup::CheckState::Failed(_)
        ));
    }

    #[test]
    fn a_wrong_value_changes_nothing() {
        let mut workspace = workspace();
        let wrong = workspace.change_option("--node-version", |option| {
            assert_eq!(OptionPlace::of(option), OptionPlace::Step(Step::Node));
            option
                .set_text("not a version")
                .map_err(|err| err.to_string())
        });
        assert!(wrong.is_err());
        assert!(workspace.plan_args().is_empty());
        assert!(workspace.change_option("--nope", |_| Ok(())).is_err());
    }
}
