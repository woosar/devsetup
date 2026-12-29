//! The rules behind the setup, shared by the interfaces that show it: which steps are
//! selected, what the options are, what a check found and how a run goes. An interface draws
//! this state and changes it; nothing in here knows how it looks.
//!
//! `plan` and `run` are on top and don't know each other, below them is `report`, and `tone`
//! is at the bottom. `options` uses none of them.

mod options;
mod plan;
mod report;
mod run;
mod tone;

pub use options::{
    OptionChange, OptionScope, OptionValue, Purpose, RunOption, RunOptions, Switch, TextKind,
};
pub use plan::{CheckState, Freshness, Plan, StepChoice};
pub use report::{OutputLine, StepReport, StepReports, StepRow};
pub use run::{ActiveRun, Filter, FinishedRun, RunSteps, StepState, SummaryRow};
pub use tone::Tone;
