use serde::Serialize;

use crate::dto::{LineDto, WorkspaceDto};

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
    /// The user closes the window during a run, which has to be confirmed.
    CloseRequested,
}

/// What prints lines.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Source {
    Check,
    Run,
}
