use devsetup::{
    CheckState, Freshness, Plan, RunMode, Session, StepChoice, StepInfo, Tone, command_text,
};
use serde::Serialize;

use crate::dto::option_dto::OptionDto;
use crate::dto::results_dto::ResultsDto;
use crate::dto::run_dto::RunDto;
use crate::dto::step_dto::StepDto;
use crate::workspace::{Phase, Support, TerminalRun, Workspace};

/// Everything the window shows, except the lines the steps print.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceDto {
    /// Why devsetup has no steps for this system, if it doesn't.
    unsupported: Option<String>,
    /// Whether the restart that WSL needed started the app.
    resumed: bool,
    platform: Option<String>,
    check: CheckDto,
    /// Why the last check may no longer be right.
    stale_because: Option<StaleDto>,
    /// Whether a run is in progress in the terminal, where the app doesn't see its steps.
    runs_in_terminal: bool,
    steps: Vec<StepDto>,
    counts: PlanCounts,
    options: Vec<OptionDto>,
    dry_run: bool,
    /// The same run on the command line.
    command: String,
    phase: PhaseDto,
}

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "state", rename_all = "camelCase")]
enum CheckDto {
    NotChecked,
    Checking {
        /// The step it works on.
        current: Option<&'static str>,
        done: usize,
        total: usize,
    },
    Done,
    Failed {
        error: String,
    },
}

/// What happened since the last check.
#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
enum StaleDto {
    OptionsChanged,
    RanInTerminal,
}

impl StaleDto {
    fn new(workspace: &Workspace) -> Option<Self> {
        match (workspace.terminal_run(), workspace.plan().freshness()) {
            (TerminalRun::Live | TerminalRun::Ended, _) => Some(Self::RanInTerminal),
            (TerminalRun::None, Freshness::OptionsChanged) => Some(Self::OptionsChanged),
            (TerminalRun::None, Freshness::Current) => None,
        }
    }
}

/// How many selected steps have to do what.
#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
struct PlanCounts {
    selected: usize,
    update: usize,
    install: usize,
    current: usize,
    failed: usize,
}

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "name", rename_all = "camelCase")]
enum PhaseDto {
    Planning,
    Running { run: RunDto },
    Finished { results: ResultsDto },
}

impl From<&Workspace> for WorkspaceDto {
    fn from(workspace: &Workspace) -> Self {
        let plan = workspace.plan();
        Self {
            unsupported: match workspace.support() {
                Support::Supported => None,
                Support::Unsupported(reason) => Some(reason.clone()),
            },
            resumed: workspace.session() == Session::Resumed,
            platform: plan.platform().map(str::to_string),
            check: plan.into(),
            stale_because: StaleDto::new(workspace),
            runs_in_terminal: workspace.terminal_run() == TerminalRun::Live,
            steps: plan
                .steps()
                .iter()
                .map(|step| StepDto::new(plan, step))
                .collect(),
            counts: plan.into(),
            options: workspace
                .options()
                .iter()
                .filter_map(OptionDto::new)
                .collect(),
            dry_run: workspace.options().mode() == RunMode::DryRun,
            command: command_text(&workspace.plan_args()),
            phase: workspace.phase().into(),
        }
    }
}

impl From<&Plan> for CheckDto {
    fn from(plan: &Plan) -> Self {
        match plan.check() {
            CheckState::NotChecked => Self::NotChecked,
            CheckState::Checking => Self::checking(plan),
            CheckState::Done => Self::Done,
            CheckState::Failed(error) => Self::Failed {
                error: error.clone(),
            },
        }
    }
}

impl CheckDto {
    /// A check goes through the steps in order, so the last one that reported is still at work.
    fn checking(plan: &Plan) -> Self {
        let checked: Vec<&StepInfo> = plan
            .steps()
            .iter()
            .filter(|step| plan.choice(step) != StepChoice::Off)
            .collect();
        let reported = checked.iter().filter(|step| plan.report(step).is_some());
        Self::Checking {
            current: reported.clone().next_back().map(|step| step.id().id()),
            done: reported.count().saturating_sub(1),
            total: checked.len(),
        }
    }
}

impl From<&Plan> for PlanCounts {
    fn from(plan: &Plan) -> Self {
        Self {
            selected: plan.selected().len(),
            update: plan.count(Tone::Update),
            install: plan.count(Tone::Install),
            current: plan.count(Tone::Ok),
            failed: plan.count(Tone::Fail),
        }
    }
}

impl From<&Phase> for PhaseDto {
    fn from(phase: &Phase) -> Self {
        match phase {
            Phase::Planning => Self::Planning,
            Phase::Running {
                run, cancel, mode, ..
            } => Self::Running {
                run: RunDto::new(run, *mode, cancel),
            },
            Phase::Finished(results) => Self::Finished {
                results: results.into(),
            },
        }
    }
}
