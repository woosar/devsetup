use devsetup::{RunMode, Step};

/// A run that is about to start.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunRequest {
    args: Vec<String>,
    mode: RunMode,
    /// The steps it should report, shown until it does.
    expected: Vec<Step>,
}

/// Which steps to run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunScope {
    /// Those selected in the plan.
    Selected,
    /// Those that failed in the last run.
    Failed,
}

impl RunRequest {
    #[must_use]
    pub fn new(args: Vec<String>, mode: RunMode, expected: Vec<Step>) -> Self {
        Self {
            args,
            mode,
            expected,
        }
    }

    #[must_use]
    pub fn args(&self) -> &[String] {
        &self.args
    }

    #[must_use]
    pub fn mode(&self) -> RunMode {
        self.mode
    }

    #[must_use]
    pub fn expected(&self) -> &[Step] {
        &self.expected
    }
}
