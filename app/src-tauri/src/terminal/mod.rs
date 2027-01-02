//! The terminal inside the window: a program in a pseudo terminal, what it prints and what the
//! user types. It knows nothing about the plan; `backend` decides what may run in it.

mod output;
mod terminal_id;
mod terminal_job;
mod terminal_size;
mod terminal_slot;
// The folder is named after the type it is about.
#[allow(clippy::module_inception)]
mod terminal;

pub use terminal::{Terminal, TerminalState};
pub use terminal_id::TerminalId;
pub use terminal_job::TerminalJob;
pub use terminal_size::TerminalSize;
pub use terminal_slot::TerminalSlot;
