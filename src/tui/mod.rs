//! The interactive screen. Each module only uses the ones below it: `terminal` is on top,
//! then `views`, `app`, the parts of its state (`plan`, `options` and `run`), and at the
//! bottom `report`, `session` and `tone`.

mod app;
mod options;
mod plan;
mod report;
mod run;
#[cfg(test)]
mod screen_tests;
mod session;
mod terminal;
mod tone;
mod views;

use std::io::IsTerminal;

use anyhow::Result;

use crate::system::Environment;

pub use session::Session;

/// How to start the interactive screen, which is for a person at a terminal who gave no
/// command-line options; `None` if this isn't one.
pub fn wanted(args: &[String]) -> Option<Session> {
    let is_terminal = std::io::stdout().is_terminal() && std::io::stdin().is_terminal();
    Session::from_args(args).filter(|_| is_terminal)
}

pub fn run(session: Session, env: Environment) -> Result<i32> {
    terminal::run(session, env)
}
