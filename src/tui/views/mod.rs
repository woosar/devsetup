//! Draws the state. Nothing in here changes it; `draw` only says how far the screen scrolls,
//! which depends on the layout.

mod common;
mod detail;
mod plan;
mod run;
mod summary;

use ratatui::Frame;

use crate::tui::app::{App, Screen};

/// Returns the last position that the log or transcript on the screen can scroll to, 0 if there
/// is none.
pub fn draw(frame: &mut Frame, app: &App) -> usize {
    common::paint_background(frame);
    match app.screen() {
        Screen::Plan => {
            plan::draw(frame, app);
            0
        }
        Screen::Detail { first_line } => detail::draw(frame, app, *first_line),
        Screen::Run { run, log } => run::draw(frame, app, run, log),
        Screen::Summary(summary) => {
            summary::draw(frame, app, summary);
            0
        }
    }
}
