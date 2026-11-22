use std::sync::mpsc::{self, Receiver, Sender};
use std::time::{Duration, Instant};

use ratatui::crossterm::event::{KeyCode, KeyEvent};

use crate::data_structures::{Event, Outcome, Record, StepInfo};
use crate::tui::data_structures::{
    AppEvent, OptionValue, Plan, Purpose, RunOptions, SPECS, ScanState, StepReport, Tone,
    run_options, step_report,
};
use crate::tui::helpers;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    Plan,
    Detail,
    Run,
    Summary,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Focus {
    Steps,
    Options,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Filter {
    All,
    Changed,
    Failed,
}

/// Work that needs the real terminal, so the screen steps aside for it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Suspend {
    Sudo,
    Terminal,
    Shell,
    Restart,
}

/// Where the guided setup stands, shown as the stepper in every header.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stage {
    Check,
    Choose,
    Install,
    Restart,
    Done,
}

pub const STAGES: [(Stage, &str); 5] = [
    (Stage::Check, "Check"),
    (Stage::Choose, "Choose"),
    (Stage::Install, "Install"),
    (Stage::Restart, "Restart"),
    (Stage::Done, "Done"),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StepState {
    Queued,
    Running,
    Done,
    Failed,
}

/// A run: what it was started with and everything it reported so far.
pub struct RunState {
    /// The step ids the plan expects, shown before the run announces them.
    pub expected: Vec<String>,
    pub reports: Vec<StepReport>,
    pub outcome: Option<Result<Outcome, String>>,
    pub dry_run: bool,
    pub follow: bool,
    pub scroll: usize,
    pub whole_log: bool,
    total: usize,
    started: Instant,
    ended: Option<Instant>,
}

/// One row of the summary table.
pub struct SummaryRow<'a> {
    pub report: &'a StepReport,
    pub record: &'a Record,
}

pub struct App {
    pub plan: Plan,
    pub options: RunOptions,
    pub screen: Screen,
    pub focus: Focus,
    pub step_cursor: usize,
    pub option_cursor: usize,
    pub editing: Option<String>,
    pub scan_stale: bool,
    pub run: Option<RunState>,
    pub detail_scroll: usize,
    pub summary_cursor: usize,
    pub filter: Filter,
    pub message: Option<String>,
    pub tick: usize,
    pub quit: bool,
    pub exit_code: i32,
    pub pending: Option<Suspend>,
    /// Set when the run installed something that only works after Windows restarts.
    pub restart_prompt: bool,
    /// This session was started by the restart it scheduled.
    pub resumed: bool,
    queued: Option<(Vec<String>, Vec<String>)>,
    scan_generation: u64,
    tx: Sender<AppEvent>,
    rx: Receiver<AppEvent>,
}

const ONLY_FLAG: &str = "--only";
const PAGE: usize = 10;

impl App {
    pub fn new(resumed: bool) -> Self {
        let (tx, rx) = mpsc::channel();
        let mut app = Self {
            plan: Plan::new(),
            options: RunOptions::new(),
            screen: Screen::Plan,
            focus: Focus::Steps,
            step_cursor: 0,
            option_cursor: 0,
            editing: None,
            scan_stale: false,
            run: None,
            detail_scroll: 0,
            summary_cursor: 0,
            filter: Filter::All,
            message: None,
            tick: 0,
            quit: false,
            exit_code: 0,
            pending: None,
            restart_prompt: false,
            resumed,
            queued: None,
            scan_generation: 0,
            tx,
            rx,
        };
        app.start_listing();
        app
    }

    // events

    pub fn drain_events(&mut self) {
        while let Ok(event) = self.rx.try_recv() {
            self.apply(event);
        }
    }

    fn apply(&mut self, event: AppEvent) {
        match event {
            AppEvent::Listed { generation, result } if generation == self.scan_generation => {
                self.listed(result)
            }
            AppEvent::Scan { generation, event } if generation == self.scan_generation => {
                step_report::absorb(&mut self.plan.reports, event)
            }
            AppEvent::Scanned { generation, result } if generation == self.scan_generation => {
                self.scanned(result)
            }
            AppEvent::Listed { .. } | AppEvent::Scan { .. } | AppEvent::Scanned { .. } => {}
            AppEvent::Run(event) => self.run_event(event),
            AppEvent::RunDone(result) => self.run_done(result),
        }
    }

    fn listed(&mut self, result: Result<crate::data_structures::Listing, String>) {
        match result {
            Ok(listing) => self.plan.listing = Some(listing),
            Err(err) => self.plan.scan = ScanState::Failed(err),
        }
    }

    fn scanned(&mut self, result: Result<Outcome, String>) {
        self.plan.scan = match result {
            Ok(_) => ScanState::Ready,
            Err(err) => ScanState::Failed(err),
        };
    }

    fn run_event(&mut self, event: Event) {
        let Some(run) = self.run.as_mut() else {
            return;
        };
        if let Event::Step { total, .. } = event {
            run.total = total;
        }
        step_report::absorb(&mut run.reports, event);
    }

    fn run_done(&mut self, result: Result<Outcome, String>) {
        let Some(run) = self.run.as_mut() else {
            return;
        };
        run.ended = Some(Instant::now());
        self.exit_code = match &result {
            Ok(outcome) => outcome.code,
            Err(_) => 1,
        };
        run.outcome = Some(result);
        self.restart_prompt = cfg!(windows) && run.needs_restart();
        self.screen = Screen::Summary;
        self.summary_cursor = 0;
    }

    /// Checks what each step would do; only ever started by the user. Runs and checks
    /// share the process's PATH and log, so a check never starts while either is going.
    pub fn rescan(&mut self) {
        if self.running() || self.scanning() {
            self.message = Some("wait until the current check or run finishes".into());
            return;
        }
        self.start_scan(true);
    }

    /// Lists the steps without checking them, so the plan has rows before the first check.
    fn start_listing(&mut self) {
        self.start_scan(false);
    }

    fn start_scan(&mut self, check: bool) {
        self.scan_generation += 1;
        self.scan_stale = false;
        self.plan.reports.clear();
        self.plan.scan = if check {
            ScanState::Scanning
        } else {
            ScanState::Idle
        };
        let args = [
            self.options.args(Purpose::Scan),
            self.plan.prerelease_args(),
        ]
        .concat();
        helpers::spawn_scan(self.scan_generation, args, check, self.tx.clone());
    }

    /// A run changed the machine, so the last check no longer says what the steps would do.
    pub fn mark_unchecked(&mut self) {
        self.scan_stale = false;
        self.plan.reports.clear();
        self.plan.scan = ScanState::Idle;
    }

    pub fn scanning(&self) -> bool {
        self.plan.scan == ScanState::Scanning
    }

    fn running(&self) -> bool {
        self.run.as_ref().is_some_and(|run| run.ended.is_none())
    }

    // plan cursor

    pub fn cursor_step(&self) -> Option<&StepInfo> {
        self.plan.steps().get(self.step_cursor)
    }

    fn toggle_cursor_step(&mut self) {
        let Some(id) = self.cursor_step().map(|step| step.id.clone()) else {
            return;
        };
        self.plan.toggle(&id);
    }

    fn toggle_cursor_prerelease(&mut self) {
        let Some(step) = self.cursor_step().cloned() else {
            return;
        };
        if self.plan.toggle_prerelease(&step) {
            self.scan_stale = true;
        } else {
            self.message = Some(format!("{} has no prerelease track", step.id));
        }
    }

    fn toggle_all(&mut self) {
        let any_selected = !self.plan.selected_ids().is_empty();
        self.plan.set_all(!any_selected);
    }

    // keys

    pub fn handle_key(&mut self, key: KeyEvent) {
        self.message = None;
        if self.editing.is_some() {
            return self.edit_key(key.code);
        }
        match self.screen {
            Screen::Plan => self.plan_key(key.code),
            Screen::Detail => self.detail_key(key.code),
            Screen::Run => self.run_key(key.code),
            Screen::Summary => self.summary_key(key.code),
        }
    }

    fn plan_key(&mut self, code: KeyCode) {
        match code {
            KeyCode::Char('q') | KeyCode::Esc => self.quit = true,
            KeyCode::Tab | KeyCode::BackTab => self.switch_focus(),
            KeyCode::Up | KeyCode::Char('k') => self.move_plan_cursor(-1),
            KeyCode::Down | KeyCode::Char('j') => self.move_plan_cursor(1),
            KeyCode::Char(' ') => self.activate(),
            KeyCode::Enter if self.focus == Focus::Options => self.activate(),
            KeyCode::Enter => self.start_plan(),
            KeyCode::Right | KeyCode::Char('l') if self.focus == Focus::Steps => self.open_detail(),
            KeyCode::Char('a') => self.toggle_all(),
            KeyCode::Char('p') if self.focus == Focus::Steps => self.toggle_cursor_prerelease(),
            KeyCode::Char('d') => self.change_option(run_options::DRY_RUN),
            KeyCode::Char('r') => self.rescan(),
            KeyCode::Char('t') if !self.scanning() => self.pending = Some(Suspend::Terminal),
            KeyCode::Char('t') => self.message = Some("wait until the check finishes".into()),
            _ => {}
        }
    }

    fn switch_focus(&mut self) {
        self.focus = match self.focus {
            Focus::Steps => Focus::Options,
            Focus::Options => Focus::Steps,
        };
    }

    fn move_plan_cursor(&mut self, delta: isize) {
        match self.focus {
            Focus::Steps => {
                self.step_cursor = step(self.step_cursor, delta, self.plan.steps().len())
            }
            Focus::Options => self.option_cursor = step(self.option_cursor, delta, SPECS.len()),
        }
    }

    fn activate(&mut self) {
        match self.focus {
            Focus::Steps => self.toggle_cursor_step(),
            Focus::Options => self.change_option(self.option_cursor),
        }
    }

    fn change_option(&mut self, index: usize) {
        match self.options.value(index) {
            OptionValue::Flag(_) => self.options.toggle(index),
            OptionValue::Value(_) if RunOptions::is_choice(index) => self.options.cycle(index),
            OptionValue::Value(text) => {
                self.editing = Some(text.clone());
                return;
            }
        }
        self.option_changed(index);
    }

    fn option_changed(&mut self, index: usize) {
        if RunOptions::scanned(index) {
            self.scan_stale = true;
        }
    }

    fn edit_key(&mut self, code: KeyCode) {
        let Some(text) = self.editing.as_mut() else {
            return;
        };
        match code {
            KeyCode::Char(c) => text.push(c),
            KeyCode::Backspace => {
                text.pop();
            }
            KeyCode::Enter => self.commit_edit(),
            KeyCode::Esc => self.editing = None,
            _ => {}
        }
    }

    fn commit_edit(&mut self) {
        let Some(text) = self.editing.take() else {
            return;
        };
        self.options
            .set_text(self.option_cursor, text.trim().to_string());
        self.option_changed(self.option_cursor);
    }

    fn open_detail(&mut self) {
        if self.cursor_step().is_some() {
            self.detail_scroll = 0;
            self.screen = Screen::Detail;
        }
    }

    fn detail_key(&mut self, code: KeyCode) {
        match code {
            KeyCode::Esc | KeyCode::Left | KeyCode::Char('h') | KeyCode::Char('q') => {
                self.screen = Screen::Plan
            }
            KeyCode::Up | KeyCode::Char('k') => {
                self.detail_scroll = self.detail_scroll.saturating_sub(1)
            }
            KeyCode::Down | KeyCode::Char('j') => self.detail_scroll += 1,
            KeyCode::PageUp => self.detail_scroll = self.detail_scroll.saturating_sub(PAGE),
            KeyCode::PageDown => self.detail_scroll += PAGE,
            _ => {}
        }
    }

    fn run_key(&mut self, code: KeyCode) {
        let Some(run) = self.run.as_mut() else {
            return;
        };
        match code {
            KeyCode::Up | KeyCode::Char('k') => run.scroll_by(-1),
            KeyCode::Down | KeyCode::Char('j') => run.scroll_by(1),
            KeyCode::PageUp => run.scroll_by(-(PAGE as isize)),
            KeyCode::PageDown => run.scroll_by(PAGE as isize),
            KeyCode::Char('f') => run.follow = !run.follow,
            KeyCode::Tab => run.whole_log = !run.whole_log,
            KeyCode::Char('c') => {
                crate::helpers::cancel();
                self.message = Some("cancelling after the current step".into());
            }
            KeyCode::Char('q') => self.message = Some("a run is in progress — c cancels it".into()),
            _ => {}
        }
    }

    fn summary_key(&mut self, code: KeyCode) {
        if self.restart_prompt {
            return self.restart_key(code);
        }
        match code {
            KeyCode::Char('q') | KeyCode::Esc => self.quit = true,
            KeyCode::Up | KeyCode::Char('k') => {
                self.summary_cursor = self.summary_cursor.saturating_sub(1)
            }
            KeyCode::Down | KeyCode::Char('j') => {
                self.summary_cursor = step(self.summary_cursor, 1, self.summary_rows().len())
            }
            KeyCode::Char('f') => self.next_filter(),
            KeyCode::Char('r') => self.rerun_failed(),
            KeyCode::Char('b') => self.back_to_plan(),
            KeyCode::Char('z') if self.can_open_shell() => self.pending = Some(Suspend::Shell),
            _ => {}
        }
    }

    fn restart_key(&mut self, code: KeyCode) {
        match code {
            KeyCode::Enter => self.pending = Some(Suspend::Restart),
            KeyCode::Char('l') | KeyCode::Esc => {
                self.restart_prompt = false;
                self.message = Some("restart Windows before you use WSL".into());
            }
            _ => {}
        }
    }

    fn next_filter(&mut self) {
        self.filter = self.filter.next();
        self.summary_cursor = 0;
    }

    fn back_to_plan(&mut self) {
        self.screen = Screen::Plan;
        self.mark_unchecked();
    }

    // runs

    /// The options plus the switched-off steps, as the command line would spell them.
    pub fn plan_args(&self) -> Vec<String> {
        [
            self.options.args(Purpose::Run),
            self.plan.prerelease_args(),
            self.plan.selection_args(),
        ]
        .concat()
    }

    fn start_plan(&mut self) {
        if self.scanning() {
            self.message = Some("wait until the check finishes".into());
            return;
        }
        self.begin(self.plan_args(), self.plan.selected_ids());
    }

    fn rerun_failed(&mut self) {
        let ids = self
            .run
            .as_ref()
            .map(RunState::failed_ids)
            .unwrap_or_default();
        let args = [
            self.options.args(Purpose::Run),
            self.plan.prerelease_args(),
            vec![ONLY_FLAG.into(), ids.join(",")],
        ]
        .concat();
        self.begin(args, ids);
    }

    fn begin(&mut self, args: Vec<String>, expected: Vec<String>) {
        if expected.is_empty() {
            self.message = Some("nothing to run".into());
            return;
        }
        self.queued = Some((args, expected));
        if cfg!(target_os = "linux") && !self.options.dry_run() {
            self.pending = Some(Suspend::Sudo);
            return;
        }
        self.launch();
    }

    /// Called after the sudo prompt: a refused password cancels the queued run.
    pub fn after_sudo(&mut self, confirmed: bool) {
        if confirmed {
            return self.launch();
        }
        self.queued = None;
        self.message = Some("sudo was not confirmed — run cancelled".into());
    }

    fn launch(&mut self) {
        let Some((args, expected)) = self.queued.take() else {
            return;
        };
        helpers::start_run(args, self.tx.clone());
        self.run = Some(RunState {
            expected,
            reports: Vec::new(),
            outcome: None,
            dry_run: self.options.dry_run(),
            follow: true,
            scroll: 0,
            whole_log: false,
            total: 0,
            started: Instant::now(),
            ended: None,
        });
        self.screen = Screen::Run;
    }

    /// A fresh shell after the run picks up the new PATH and shell config (Linux and macOS).
    pub fn can_open_shell(&self) -> bool {
        cfg!(unix) && self.run.as_ref().is_some_and(RunState::changed)
    }

    pub fn stage(&self) -> Stage {
        match (self.screen, self.restart_prompt, self.scanning()) {
            (Screen::Plan | Screen::Detail, _, true) => Stage::Check,
            (Screen::Plan | Screen::Detail, _, false) => Stage::Choose,
            (Screen::Run, _, _) => Stage::Install,
            (Screen::Summary, true, _) => Stage::Restart,
            (Screen::Summary, false, _) => Stage::Done,
        }
    }

    pub fn summary_rows(&self) -> Vec<SummaryRow<'_>> {
        self.run
            .as_ref()
            .map(|run| run.rows(self.filter))
            .unwrap_or_default()
    }
}

impl RunState {
    pub fn elapsed(&self) -> Duration {
        self.ended.unwrap_or_else(Instant::now) - self.started
    }

    pub fn running(&self) -> bool {
        self.ended.is_none()
    }

    pub fn step_count(&self) -> usize {
        self.total.max(self.expected.len()).max(self.reports.len())
    }

    pub fn step_name(&self, index: usize) -> String {
        let announced = self.reports.get(index).map(|report| report.id.as_str());
        announced
            .or(self.expected.get(index).map(String::as_str))
            .unwrap_or("…")
            .to_string()
    }

    pub fn step_state(&self, index: usize) -> StepState {
        let Some(report) = self.reports.get(index) else {
            return StepState::Queued;
        };
        let current = index + 1 == self.reports.len() && self.running();
        match (current, report.failed()) {
            (true, _) => StepState::Running,
            (false, true) => StepState::Failed,
            (false, false) => StepState::Done,
        }
    }

    pub fn progress(&self) -> (usize, usize) {
        let done = (0..self.step_count())
            .filter(|index| matches!(self.step_state(*index), StepState::Done | StepState::Failed))
            .count();
        (done, self.step_count())
    }

    pub fn current(&self) -> Option<&StepReport> {
        self.reports.last()
    }

    pub fn failed_ids(&self) -> Vec<String> {
        self.reports
            .iter()
            .filter(|report| report.failed())
            .map(|report| report.id.clone())
            .collect()
    }

    fn records(&self) -> impl Iterator<Item = (&StepReport, &Record)> {
        self.reports
            .iter()
            .flat_map(|report| report.records.iter().map(move |record| (report, record)))
    }

    pub fn needs_restart(&self) -> bool {
        !self.dry_run && self.records().any(|(_, record)| record.needs_reboot())
    }

    pub fn failures(&self) -> usize {
        self.records()
            .filter(|(_, record)| record.tone() == Tone::Fail)
            .count()
    }

    pub fn changed(&self) -> bool {
        !self.dry_run && self.records().any(|(_, record)| record.status.changes())
    }

    pub fn tones(&self) -> Vec<Tone> {
        self.records().map(|(_, record)| record.tone()).collect()
    }

    fn scroll_by(&mut self, delta: isize) {
        self.follow = false;
        self.scroll = self.scroll.saturating_add_signed(delta);
    }

    fn rows(&self, filter: Filter) -> Vec<SummaryRow<'_>> {
        self.records()
            .filter(|(_, record)| filter.keeps(record))
            .map(|(report, record)| SummaryRow { report, record })
            .collect()
    }

    /// Follow-ups the steps asked for: new shells and reboots.
    pub fn notes(&self) -> Vec<String> {
        self.records()
            .filter(|(_, record)| record.needs_new_shell())
            .map(|(_, record)| format!("{}: {}", record.tool, record.detail))
            .collect()
    }

    pub fn log(&self) -> Option<String> {
        let outcome = self.outcome.as_ref()?.as_ref().ok()?;
        outcome.log.as_ref().map(|path| path.display().to_string())
    }

    pub fn error(&self) -> Option<&str> {
        self.outcome.as_ref()?.as_ref().err().map(String::as_str)
    }
}

impl Filter {
    fn next(self) -> Self {
        match self {
            Filter::All => Filter::Changed,
            Filter::Changed => Filter::Failed,
            Filter::Failed => Filter::All,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Filter::All => "all",
            Filter::Changed => "changed",
            Filter::Failed => "failed",
        }
    }

    fn keeps(self, record: &Record) -> bool {
        match self {
            Filter::All => true,
            Filter::Changed => record.status.changes(),
            Filter::Failed => record.tone() == Tone::Fail,
        }
    }
}

/// Moves a cursor within `0..len`, clamped at both ends.
fn step(cursor: usize, delta: isize, len: usize) -> usize {
    cursor
        .saturating_add_signed(delta)
        .min(len.saturating_sub(1))
}
