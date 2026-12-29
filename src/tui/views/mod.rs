//! Draws the state. Nothing in here changes it.

mod common;
mod detail;
mod plan;
mod run;
mod summary;

use ratatui::Frame;

use crate::tui::app::{App, Screen};

pub fn draw(frame: &mut Frame, app: &App) {
    common::paint_background(frame);
    match app.screen() {
        Screen::Plan => plan::draw(frame, app),
        Screen::Detail { first_line } => detail::draw(frame, app, *first_line),
        Screen::Run { run, log } => run::draw(frame, app, run, log),
        Screen::Summary(summary) => summary::draw(frame, app, summary),
    }
}
