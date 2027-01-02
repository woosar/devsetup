use serde::Serialize;

use crate::dto::{LineDto, TerminalDto, WorkspaceDto};

/// What the window is told while it is open.
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Update {
    /// Everything except the lines the steps print.
    Workspace { workspace: Box<WorkspaceDto> },
    /// A step printed more lines.
    Lines {
        source: Source,
        step: &'static str,
        lines: Vec<LineDto>,
    },
    /// A check or a run starts, so the lines of the one before are gone.
    LinesCleared { source: Source },
    /// The terminal at the bottom of the window, if it is open. What it prints has a channel
    /// of its own.
    Terminal { terminal: Option<TerminalDto> },
    /// The user wants to quit, which has to be confirmed because it ends `interrupts`.
    CloseRequested { interrupts: Interrupted },
    /// An update that was asked for in the tray waits for the password for sudo.
    PasswordNeeded,
    /// Something that was asked for in the tray can't be done, with the reason.
    Refused { reason: String },
}

/// What ends in the middle if the app quits now.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Interrupted {
    Run,
    Terminal,
}

/// What prints lines.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Source {
    Check,
    Run,
}
