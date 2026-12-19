use crate::output::Record;
use crate::step::Step;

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

/// What a run reports while it works, for a screen that draws it instead of the console.
#[derive(Debug, Clone)]
pub enum Event {
    Step {
        id: Step,
        label: String,
        total: usize,
    },
    Line {
        kind: LineKind,
        text: String,
    },
    Record(Record),
}
