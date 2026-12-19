use crate::runner::CancelToken;
use crate::step::Step;

/// What the event loop should do for the screen, which can't do it itself.
#[derive(Debug, Clone)]
pub enum Effect {
    Check(CheckRequest),
    Run {
        args: Vec<String>,
        cancel: CancelToken,
    },
    /// Ask for the sudo password, then start the run.
    ConfirmSudo(RunRequest),
    /// Run these arguments with the plain output, outside the screen.
    RunPlain(Vec<String>),
    OpenShell,
    /// Restart Windows and come back after the sign-in.
    Restart,
    Quit,
}

/// Tells a check from the ones before it, so that a late answer is ignored.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CheckId(u64);

impl CheckId {
    #[must_use]
    pub fn next(self) -> Self {
        Self(self.0 + 1)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckRequest {
    pub id: CheckId,
    pub args: Vec<String>,
    pub scope: CheckScope,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CheckScope {
    /// Only which steps there are, so that the plan has rows before the first check.
    ListOnly,
    /// And what each of them would do.
    DryRun,
}

/// A run that is about to start: its arguments, and the steps it is expected to report.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunRequest {
    pub args: Vec<String>,
    pub expected: Vec<Step>,
}
