//! Draws whole screens into memory and compares them with the files in `screen_tests/`, so a
//! change to a screen shows up as a diff. After a wanted change, run the tests once with
//! `UPDATE_SCREENS=1` and check the diff.
//!
//! What is only a colour on the screen has a mark in the files: `>` in the first column is the
//! selected row and `!` a failed one, `╔` starts the focused pane, and `[ ]` surrounds keys and
//! the current stage.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use crate::output::{Event, LineKind, Record, Status};
use crate::restart::Session;
use crate::runner::{Listing, Outcome};
use crate::step::Step;
use crate::system::Environment;
use crate::tui::app::{App, AppEvent, CheckId, Effect};
use crate::tui::tone::{ACCENT, FAILED_BG, SELECTED_BG};
use crate::tui::views;

const WIDTH: u16 = 160;
const HEIGHT: u16 = 40;

/// The app as a person uses it: keys go in, events arrive, screens come out.
struct Driver {
    app: App,
    /// The latest check that was asked for.
    check: CheckId,
}

impl Driver {
    fn new() -> Self {
        let mut app = App::new(Session::New, None);
        let Effect::Check(listing) = app.list_steps() else {
            panic!("steps are listed by a check")
        };
        Self {
            app,
            check: listing.id(),
        }
    }

    fn listed() -> Self {
        let mut driver = Self::new();
        driver.list();
        driver
    }

    fn checked() -> Self {
        let mut driver = Self::listed();
        driver.check();
        check_events()
            .into_iter()
            .for_each(|event| driver.check_event(event));
        driver.check_done(Ok(Outcome::new(0, None)));
        driver
    }

    fn list(&mut self) {
        self.app.apply(AppEvent::Listed {
            id: self.check,
            result: Ok(Listing::sample()),
        });
    }

    /// Starts a check, which lists the steps again first.
    fn check(&mut self) {
        if let Some(Effect::Check(request)) = self.press(KeyCode::Char('r')) {
            self.check = request.id();
        }
        self.list();
    }

    fn check_event(&mut self, event: Event) {
        self.app.apply(AppEvent::Check {
            id: self.check,
            event,
        });
    }

    fn check_done(&mut self, result: Result<Outcome, String>) {
        self.app.apply(AppEvent::Checked {
            id: self.check,
            result,
        });
    }

    /// Starts the selected steps, with the password prompt confirmed on Linux.
    fn run(&mut self) {
        if let Some(Effect::ConfirmSudo(request)) = self.press(KeyCode::Enter) {
            self.app.start_run(request);
        }
    }

    fn run_event(&mut self, event: Event) {
        self.app.apply(AppEvent::Run(event));
    }

    fn run_done(&mut self, result: Result<Outcome, String>) {
        self.app.apply(AppEvent::RunDone(result));
    }

    /// Like the event loop, which draws the screen before every key.
    fn press(&mut self, code: KeyCode) -> Option<Effect> {
        let (_, scroll_end) = self.draw();
        self.app.drawn(scroll_end);
        self.app.handle_key(KeyEvent::new(code, KeyModifiers::NONE))
    }

    fn press_times(&mut self, code: KeyCode, times: usize) {
        (0..times).for_each(|_| drop(self.press(code)));
    }

    fn type_text(&mut self, text: &str) {
        text.chars()
            .for_each(|character| drop(self.press(KeyCode::Char(character))));
    }

    /// Opens the Node version, the tenth option, for editing.
    fn edit_node_version(&mut self) {
        self.press(KeyCode::Tab);
        self.press_times(KeyCode::Down, 9);
        self.press(KeyCode::Char(' '));
    }

    /// The drawn screen and how far it scrolls.
    fn draw(&self) -> (Terminal<TestBackend>, usize) {
        let mut terminal = Terminal::new(TestBackend::new(WIDTH, HEIGHT)).unwrap();
        let mut scroll_end = 0;
        terminal
            .draw(|frame| scroll_end = views::draw(frame, &self.app))
            .unwrap();
        (terminal, scroll_end)
    }

    /// The screen as text.
    fn screen(&self) -> String {
        let (terminal, _) = self.draw();
        let buffer = terminal.backend().buffer();
        (0..HEIGHT).fold(String::new(), |mut text, row| {
            let cells: Vec<_> = (0..WIDTH).map(|column| &buffer[(column, row)]).collect();
            let mark = if cells.iter().any(|cell| cell.bg == SELECTED_BG) {
                '>'
            } else if cells.iter().any(|cell| cell.bg == FAILED_BG) {
                '!'
            } else {
                ' '
            };
            let line: String = cells
                .iter()
                .enumerate()
                .map(|(column, cell)| match cell.symbol() {
                    "╭" if cell.fg == ACCENT => "╔",
                    " " if cell.bg == ACCENT => {
                        let opens = column == 0 || cells[column - 1].bg != ACCENT;
                        if opens { "[" } else { "]" }
                    }
                    symbol => symbol,
                })
                .collect();
            let _ = writeln!(text, "{}", format!("{mark}{line}").trim_end());
            text
        })
    }

    fn assert_screen(&self, name: &str) {
        let path = expected(name);
        let drawn = self.screen();
        if Environment::read().variable("UPDATE_SCREENS").is_some() {
            std::fs::write(&path, drawn).unwrap();
            return;
        }
        let wanted = std::fs::read_to_string(&path).unwrap_or_default();
        assert!(
            drawn == wanted,
            "{name} differs from {}; it was drawn as:\n{drawn}",
            path.display()
        );
    }
}

fn expected(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src/tui/screen_tests")
        .join(format!("{name}.txt"))
}

fn step(id: Step, label: &str) -> Event {
    Event::Step {
        id,
        label: label.into(),
        total: 4,
    }
}

fn line(kind: LineKind, text: &str) -> Event {
    Event::Line {
        kind,
        text: text.into(),
    }
}

fn record(tool: &str, status: Status, version: &str, detail: &str) -> Event {
    Event::Record(Record::new(tool, status, version, detail))
}

/// One step of each kind: current, with several records, to install, and failed.
fn check_events() -> Vec<Event> {
    vec![
        step(Step::Git, "Git"),
        line(LineKind::Phase, "A) Checking whether Git is installed"),
        line(LineKind::Ok, "Git is up to date (2.51.0)."),
        record("Git", Status::UpToDate, "2.51.0", ""),
        step(Step::Rust, "Rust (rustup, stable toolchain)"),
        line(LineKind::Act, "would run: rustup update"),
        record("Rust", Status::WouldUpdate, "1.98.0", "-> 1.99.1"),
        step(Step::DotNet, ".NET SDK latest (stable) + Aspire tooling"),
        line(LineKind::Act, "would run: winget upgrade"),
        record("DotNet", Status::WouldUpdate, "10.0.100", "-> 10.0.101"),
        record("Aspire", Status::UpToDate, "13.4.6", ""),
        step(Step::Node, "Node latest via nvm (+ corepack, pnpm)"),
        line(LineKind::Act, "would run: nvm install 26.15.1"),
        record("Node", Status::WouldInstall, "", "-> 26.15.1"),
    ]
}

/// A dry run, because what the summary offers after a real one differs between systems.
fn dry_run() -> Driver {
    let mut driver = Driver::listed();
    driver.press(KeyCode::Char('d'));
    driver.run();
    driver
}

fn finished_dry_run() -> Driver {
    let mut driver = dry_run();
    check_events()
        .into_iter()
        .for_each(|event| driver.run_event(event));
    driver.run_event(line(LineKind::Fail, "nodejs.org could not be reached"));
    driver.run_event(record("pnpm", Status::Failed, "12.1.0", "prepare exit 1"));
    driver.run_done(Ok(Outcome::new(1, Some("logs/devsetup.log".into()))));
    driver
}

#[test]
fn plan_without_steps() {
    Driver::new().assert_screen("plan_without_steps");
}

#[test]
fn plan_listed() {
    Driver::listed().assert_screen("plan_listed");
}

#[test]
fn plan_checking() {
    let mut driver = Driver::listed();
    driver.check();
    check_events()
        .into_iter()
        .take(4)
        .for_each(|event| driver.check_event(event));
    driver.assert_screen("plan_checking");
}

#[test]
fn plan_checked() {
    let mut driver = Driver::checked();
    driver.press_times(KeyCode::Down, 2);
    driver.assert_screen("plan_checked");
}

#[test]
fn plan_with_deselected_and_prerelease_steps() {
    let mut driver = Driver::checked();
    driver.press(KeyCode::Down);
    driver.press(KeyCode::Char(' '));
    driver.press(KeyCode::Down);
    driver.press(KeyCode::Char('p'));
    driver.assert_screen("plan_changed_steps");
}

#[test]
fn plan_with_a_failed_check() {
    let mut driver = Driver::listed();
    driver.check();
    driver.check_done(Err("winget was not found on PATH.\nInstall it".into()));
    driver.assert_screen("plan_check_failed");
}

#[test]
fn plan_with_changed_options() {
    let mut driver = Driver::checked();
    driver.press(KeyCode::Tab);
    driver.press_times(KeyCode::Down, 5);
    driver.press(KeyCode::Char(' '));
    driver.assert_screen("plan_changed_options");
}

#[test]
fn plan_while_editing() {
    let mut driver = Driver::checked();
    driver.edit_node_version();
    driver.press_times(KeyCode::Backspace, 6);
    driver.type_text("lt");
    driver.assert_screen("plan_editing");
}

#[test]
fn plan_with_a_wrong_value() {
    let mut driver = Driver::checked();
    driver.edit_node_version();
    driver.press_times(KeyCode::Backspace, 6);
    driver.type_text("22.x");
    driver.press(KeyCode::Enter);
    driver.assert_screen("plan_wrong_value");
}

#[test]
fn plan_with_a_message() {
    let mut driver = Driver::checked();
    driver.press(KeyCode::Char('p'));
    driver.assert_screen("plan_message");
}

#[test]
fn detail() {
    let mut driver = Driver::checked();
    driver.press_times(KeyCode::Down, 2);
    driver.press(KeyCode::Right);
    driver.assert_screen("detail");
}

#[test]
fn run_before_the_first_step() {
    dry_run().assert_screen("run_starting");
}

#[test]
fn run_following_a_step() {
    let mut driver = dry_run();
    check_events()
        .into_iter()
        .take(6)
        .for_each(|event| driver.run_event(event));
    driver.assert_screen("run_following");
}

#[test]
fn run_with_the_whole_log_scrolled() {
    let mut driver = dry_run();
    check_events()
        .into_iter()
        .take(6)
        .for_each(|event| driver.run_event(event));
    driver.press(KeyCode::Tab);
    driver.press(KeyCode::Up);
    driver.assert_screen("run_whole_log");
}

/// More numbered lines than fit on a screen.
fn many_lines() -> impl Iterator<Item = Event> {
    (0..100).map(|number| line(LineKind::Info, &format!("line {number}.")))
}

#[test]
fn a_running_log_scrolls_up_from_its_end() {
    let mut driver = dry_run();
    driver.run_event(step(Step::Git, "Git"));
    many_lines().for_each(|event| driver.run_event(event));
    // The list of steps shows the newest line too.
    let count = |driver: &Driver, text: &str| driver.screen().matches(text).count();
    assert_eq!(count(&driver, "line 99."), 2);
    driver.press(KeyCode::Up);
    assert_eq!(count(&driver, "line 99."), 1);
    assert_eq!(count(&driver, "line 98."), 1);
}

#[test]
fn a_transcript_scrolls_up_right_after_its_end() {
    let mut driver = Driver::listed();
    driver.check();
    driver.check_event(step(Step::Git, "Git"));
    many_lines().for_each(|event| driver.check_event(event));
    driver.press(KeyCode::Down);
    driver.press(KeyCode::Right);
    driver.press_times(KeyCode::PageDown, 30);
    assert!(driver.screen().contains("line 99."));
    driver.press(KeyCode::Up);
    let screen = driver.screen();
    assert!(screen.contains("line 98.") && !screen.contains("line 99."));
}

#[test]
fn summary() {
    let mut driver = finished_dry_run();
    driver.press_times(KeyCode::Down, 5);
    driver.assert_screen("summary");
}

#[test]
fn summary_of_changes() {
    let mut driver = finished_dry_run();
    driver.press(KeyCode::Char('f'));
    driver.assert_screen("summary_changed");
}

#[test]
fn summary_of_failures() {
    let mut driver = finished_dry_run();
    driver.press_times(KeyCode::Char('f'), 2);
    driver.assert_screen("summary_failed");
}

#[test]
fn summary_of_a_run_that_did_not_start() {
    let mut driver = dry_run();
    driver.run_done(Err("winget was not found on PATH.".into()));
    driver.assert_screen("summary_not_started");
}

/// Only Windows restarts for WSL.
#[cfg(windows)]
#[test]
fn summary_with_the_restart_question() {
    let mut driver = Driver::listed();
    driver.run();
    driver.run_event(step(Step::Wsl, "WSL"));
    driver.run_event(record("WSL", Status::Installed, "", "reboot required"));
    driver.run_done(Ok(Outcome::new(0, None)));
    driver.assert_screen("summary_restart");
}
