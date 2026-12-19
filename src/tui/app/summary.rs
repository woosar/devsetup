use crate::tui::app::cursor::moved;
use crate::tui::run::{Filter, FinishedRun, SummaryRow};

/// The results of a run, and what the user looks at in them.
#[derive(Debug, Clone)]
pub struct Summary {
    run: FinishedRun,
    filter: Filter,
    cursor: usize,
    restart: RestartQuestion,
}

/// Whether to restart Windows, which WSL needs before it works.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RestartQuestion {
    Open,
    /// There is no need to ask, or the user answered.
    Settled,
}

impl Summary {
    #[must_use]
    pub fn new(run: FinishedRun) -> Self {
        let restart = if cfg!(windows) && run.needs_restart() {
            RestartQuestion::Open
        } else {
            RestartQuestion::Settled
        };
        Self {
            run,
            filter: Filter::default(),
            cursor: 0,
            restart,
        }
    }

    #[must_use]
    pub fn run(&self) -> &FinishedRun {
        &self.run
    }

    #[must_use]
    pub fn filter(&self) -> Filter {
        self.filter
    }

    #[must_use]
    pub fn cursor(&self) -> usize {
        self.cursor
    }

    #[must_use]
    pub fn restart(&self) -> RestartQuestion {
        self.restart
    }

    #[must_use]
    pub fn rows(&self) -> Vec<SummaryRow<'_>> {
        self.run.rows(self.filter)
    }

    pub fn move_cursor(&mut self, delta: isize) {
        self.cursor = moved(self.cursor, delta, self.rows().len());
    }

    pub fn next_filter(&mut self) {
        self.filter = self.filter.next();
        self.cursor = 0;
    }

    pub fn settle_restart(&mut self) {
        self.restart = RestartQuestion::Settled;
    }

    /// A fresh shell after the run picks up the new PATH and shell config (Linux and macOS).
    #[must_use]
    pub fn offers_shell(&self) -> bool {
        cfg!(unix) && self.run.changed()
    }
}
