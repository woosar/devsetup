use serde::{Deserialize, Serialize};

use crate::terminal::{Terminal, TerminalJob, TerminalState};

/// The terminal at the bottom of the window.
#[derive(Debug, Clone, Serialize)]
pub struct TerminalDto {
    /// Another one for each terminal, so that the window starts with an empty screen.
    id: u32,
    job: TerminalJobDto,
    title: String,
    state: TerminalStateDto,
}

/// What to run in the terminal.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TerminalJobDto {
    /// The current plan.
    Run,
    Shell,
}

#[derive(Debug, Clone, Copy, Serialize)]
#[serde(tag = "name", rename_all = "camelCase")]
enum TerminalStateDto {
    Running,
    Ended { code: u32 },
}

/// What to do if something still runs in the terminal.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum IfBusy {
    /// Nothing, and say so.
    Ask,
    /// End it, because the user confirmed it.
    End,
}

/// What came of opening or closing the terminal.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum TerminalAnswer {
    Done,
    /// Something still runs in it, so the user has to confirm.
    Busy,
}

impl From<&Terminal> for TerminalDto {
    fn from(terminal: &Terminal) -> Self {
        Self {
            id: terminal.id().number(),
            job: terminal.job().into(),
            title: terminal.job().title(),
            state: terminal.state().into(),
        }
    }
}

impl From<&TerminalJob> for TerminalJobDto {
    fn from(job: &TerminalJob) -> Self {
        match job {
            TerminalJob::Run(_) => Self::Run,
            TerminalJob::Shell => Self::Shell,
        }
    }
}

impl From<TerminalState> for TerminalStateDto {
    fn from(state: TerminalState) -> Self {
        match state {
            TerminalState::Running => Self::Running,
            TerminalState::Ended(code) => Self::Ended { code },
        }
    }
}
