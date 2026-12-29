//! The options an interface offers, each one an option of the command line.

mod option_value;
mod run_option;
mod run_options;
mod text_kind;

pub use option_value::{OptionValue, Switch};
pub use run_option::{OptionChange, OptionScope, RunOption};
pub use run_options::{Purpose, RunOptions};
pub use text_kind::TextKind;
