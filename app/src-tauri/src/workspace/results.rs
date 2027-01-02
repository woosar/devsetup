use devsetup::{FinishedRun, RunMode, Step};

/// A run that ended, and what the user has to decide about it.
#[derive(Debug, Clone)]
pub struct Results {
    run: FinishedRun,
    mode: RunMode,
    expected: Vec<Step>,
    ending: Ending,
    restart: RestartQuestion,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ending {
    Completed,
    /// The user stopped it, so steps may be missing.
    Cancelled,
}

/// Whether to restart Windows, which WSL needs before it works.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RestartQuestion {
    Open,
    /// Windows restarts in a moment.
    Scheduled,
    /// There is no need to ask, or the user said later.
    Settled,
}

impl Results {
    /// `expected` are the steps that the plan had for the run.
    #[must_use]
    pub fn new(run: FinishedRun, mode: RunMode, expected: Vec<Step>, ending: Ending) -> Self {
        let restart = if cfg!(windows) && run.needs_restart() {
            RestartQuestion::Open
        } else {
            RestartQuestion::Settled
        };
        Self {
            run,
            mode,
            expected,
            ending,
            restart,
        }
    }

    #[must_use]
    pub fn run(&self) -> &FinishedRun {
        &self.run
    }

    #[must_use]
    pub fn mode(&self) -> RunMode {
        self.mode
    }

    #[must_use]
    pub fn ending(&self) -> Ending {
        self.ending
    }

    #[must_use]
    pub fn restart(&self) -> RestartQuestion {
        self.restart
    }

    pub fn answer_restart(&mut self, answer: RestartQuestion) {
        self.restart = answer;
    }

    /// The planned steps that never started.
    #[must_use]
    pub fn missed(&self) -> Vec<Step> {
        self.expected
            .iter()
            .copied()
            .filter(|step| self.run.reports().of(*step).is_none())
            .collect()
    }
}
