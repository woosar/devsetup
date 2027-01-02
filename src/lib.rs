//! What devsetup does, for the programs that offer it: the `devsetup` command with its text
//! screen, and other interfaces.
//!
//! The names below are the whole interface. A program reads the `Environment`, lists the steps
//! with `listing` and checks or runs them with `execute`, which reports every `Event` on a
//! channel and stops early through a `CancelToken`. A check is a dry run of all steps. `Plan`,
//! `RunOptions`, `ActiveRun` and `FinishedRun` hold what an interface shows meanwhile.

mod context;
mod install;
mod options;
mod output;
mod packages;
mod programs;
mod restart;
mod runner;
mod setup;
mod step;
mod steps;
mod system;
mod tui;

// The `devsetup` command: its command line and its text screen.
pub use runner::run as run_command_line;
pub use tui::{run as run_text_screen, wanted as text_screen_session};

// Listing, checking and running the steps. `CliArgs` is only parsed and passed on here; what
// it holds is for the steps.
pub use options::CliArgs;
pub use output::{Event, LineKind, OutputTarget, Record, Status};
pub use runner::{CancelToken, Listing, Outcome, StepInfo, execute, listing};
pub use step::{Step, UnknownStep};
pub use system::{Environment, Platform};

// A shell that finds what a run installed.
pub use programs::new_shell;

// The restart that WSL needs, and how a program came to start.
pub use restart::{RESTART_DELAY_SECONDS, ResumeIn, Session, restart};

// The rules every interface follows, with the types they take and return.
pub use options::palette::{PALETTES, Palette};
pub use options::{RunMode, Track, command_text, saved_theme};
pub use setup::{
    ActiveRun, CheckState, Filter, FinishedRun, Freshness, OptionChange, OptionScope, OptionValue,
    OutputLine, Plan, Purpose, RunOption, RunOptions, RunSteps, StepChoice, StepReport,
    StepReports, StepRow, StepState, SummaryRow, Switch, TextKind, Tone,
};
