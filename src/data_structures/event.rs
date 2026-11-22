use crate::data_structures::Status;

/// What a line of output is, by the marker the console shows in front of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineKind {
    Phase,
    Ok,
    Act,
    Warn,
    Fail,
    Skip,
    Info,
    /// A line printed by a program a step started (winget, apt, rustup, ...).
    Output,
}

/// One tool's outcome: a row of the summary table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Record {
    pub tool: String,
    pub status: Status,
    pub version: String,
    pub detail: String,
}

/// What a run reports while it works, for a screen that draws it instead of the console.
#[derive(Debug, Clone)]
pub enum Event {
    Step {
        id: String,
        label: String,
        total: usize,
    },
    Line {
        kind: LineKind,
        text: String,
    },
    Record(Record),
}
