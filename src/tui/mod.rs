mod data_structures;
#[cfg(test)]
mod screen_tests;
mod terminal;
mod views;

use std::io::IsTerminal;

use anyhow::Result;

use crate::system::Environment;
use crate::tui::data_structures::TuiArgs;

/// The interactive screen is for a person at a terminal who gave no command-line options.
pub fn wanted(args: &[String]) -> bool {
    std::io::stdout().is_terminal()
        && std::io::stdin().is_terminal()
        && TuiArgs::parse(args).is_ok()
}

pub fn run(args: &[String], env: Environment) -> Result<i32> {
    terminal::run(&TuiArgs::parse(args)?, env)
}
