mod common;
mod detail;
mod plan;
mod run;
mod summary;

use ratatui::Frame;

use crate::tui::data_structures::{App, Screen};

pub fn draw(frame: &mut Frame, app: &App) {
    common::paint_background(frame);
    match app.screen {
        Screen::Plan => plan::draw(frame, app),
        Screen::Detail => detail::draw(frame, app),
        Screen::Run => run::draw(frame, app),
        Screen::Summary => summary::draw(frame, app),
    }
}
