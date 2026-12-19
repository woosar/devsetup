use std::time::{Duration, Instant};

use ratatui::crossterm::event::{KeyCode, KeyEvent};

use crate::options::palette::Palette;
use crate::output::{Event, Record};
use crate::runner::{CancelToken, Outcome, StepInfo};
use crate::step::Step;
use crate::tui::data_structures::{
    AppEvent, CheckId, CheckRequest, CheckScope, Effect, OptionValue, Plan, Purpose, RunOptions,
    RunRequest, SPECS, ScanState, StepReport, Tone, run_options, step_report,
};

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
    /// The steps the plan expects, shown before the run announces them.
    pub expected: Vec<Step>,
    pub reports: Vec<StepReport>,
    pub outcome: Option<Result<Outcome, String>>,
    pub dry_run: bool,
    pub follow: bool,
    pub scroll: usize,
    pub whole_log: bool,
    cancel: CancelToken,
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
    pub exit_code: i32,
    /// Set when the run installed something that only works after Windows restarts.
    pub restart_prompt: bool,
    /// This session was started by the restart it scheduled.
    pub resumed: bool,
    check: CheckId,
}

const ONLY_FLAG: &str = "--only";
const PAGE: usize = 10;

impl App {
    /// `saved_theme` is the one the last run applied.
    pub fn new(resumed: bool, saved_theme: Option<&Palette>) -> Self {
        Self {
            plan: Plan::new(),
            options: RunOptions::new(saved_theme),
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
            exit_code: 0,
            restart_prompt: false,
            resumed,
            check: CheckId::default(),
        }
    }

    // events

    pub fn apply(&mut self, event: AppEvent) {
        match event {
            AppEvent::Listed { id, result } if id == self.check => self.listed(result),
            AppEvent::Check { id, event } if id == self.check => {
                step_report::absorb(&mut self.plan.reports, event)
            }
            AppEvent::Checked { id, result } if id == self.check => self.scanned(result),
            AppEvent::Listed { .. } | AppEvent::Check { .. } | AppEvent::Checked { .. } => {}
            AppEvent::Run(event) => self.run_event(event),
            AppEvent::RunDone(result) => self.run_done(result),
        }
    }

    fn listed(&mut self, result: Result<crate::runner::Listing, String>) {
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
            Ok(outcome) => outcome.code(),
            Err(_) => 1,
        };
        run.outcome = Some(result);
        self.restart_prompt = cfg!(windows) && run.needs_restart();
        self.screen = Screen::Summary;
        self.summary_cursor = 0;
    }

    /// Checks what each step would do; only ever started by the user. It never
    /// starts while a run or another check is going: a run changes what the check looks at.
    fn rescan(&mut self) -> Option<Effect> {
        if self.running() || self.scanning() {
            self.message = Some("wait until the current check or run finishes".into());
            return None;
        }
        Some(self.request_check(CheckScope::DryRun))
    }

    /// Lists the steps without checking them, so the plan has rows before the first check.
    pub fn list_steps(&mut self) -> Effect {
        self.request_check(CheckScope::ListOnly)
    }

    fn request_check(&mut self, scope: CheckScope) -> Effect {
        self.check = self.check.next();
        self.scan_stale = false;
        self.plan.reports.clear();
        self.plan.scan = match scope {
            CheckScope::ListOnly => ScanState::Idle,
            CheckScope::DryRun => ScanState::Scanning,
        };
        let args = [
            self.options.args(Purpose::Scan),
            self.plan.prerelease_args(),
        ]
        .concat();
        Effect::Check(CheckRequest {
            id: self.check,
            args,
            scope,
        })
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
        let Some(id) = self.cursor_step().map(StepInfo::id) else {
            return;
        };
        self.plan.toggle(id);
    }

    fn toggle_cursor_prerelease(&mut self) {
        let Some(step) = self.cursor_step().cloned() else {
            return;
        };
        if self.plan.toggle_prerelease(&step) {
            self.scan_stale = true;
        } else {
            self.message = Some(format!("{} has no prerelease track", step.id()));
        }
    }

    fn toggle_all(&mut self) {
        let any_selected = !self.plan.selected_ids().is_empty();
        self.plan.set_all(!any_selected);
    }

    // keys

    /// Returns what has to happen outside the screen because of the key.
    pub fn handle_key(&mut self, key: KeyEvent) -> Option<Effect> {
        self.message = None;
        if self.editing.is_some() {
            self.edit_key(key.code);
            return None;
        }
        match self.screen {
            Screen::Plan => self.plan_key(key.code),
            Screen::Detail => {
                self.detail_key(key.code);
                None
            }
            Screen::Run => {
                self.run_key(key.code);
                None
            }
            Screen::Summary => self.summary_key(key.code),
        }
    }

    fn plan_key(&mut self, code: KeyCode) -> Option<Effect> {
        match code {
            KeyCode::Char('q') | KeyCode::Esc => return Some(Effect::Quit),
            KeyCode::Tab | KeyCode::BackTab => self.switch_focus(),
            KeyCode::Up | KeyCode::Char('k') => self.move_plan_cursor(-1),
            KeyCode::Down | KeyCode::Char('j') => self.move_plan_cursor(1),
            KeyCode::Char(' ') => self.activate(),
            KeyCode::Enter if self.focus == Focus::Options => self.activate(),
            KeyCode::Enter => return self.start_plan(),
            KeyCode::Right | KeyCode::Char('l') if self.focus == Focus::Steps => self.open_detail(),
            KeyCode::Char('a') => self.toggle_all(),
            KeyCode::Char('p') if self.focus == Focus::Steps => self.toggle_cursor_prerelease(),
            KeyCode::Char('d') => self.change_option(run_options::DRY_RUN),
            KeyCode::Char('r') => return self.rescan(),
            KeyCode::Char('t') if !self.scanning() => {
                return Some(Effect::RunPlain(self.plan_args()));
            }
            KeyCode::Char('t') => self.message = Some("wait until the check finishes".into()),
            _ => {}
        }
        None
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
                run.cancel.cancel();
                self.message = Some("cancelling after the current step".into());
            }
            KeyCode::Char('q') => self.message = Some("a run is in progress — c cancels it".into()),
            _ => {}
        }
    }

    fn summary_key(&mut self, code: KeyCode) -> Option<Effect> {
        if self.restart_prompt {
            return self.restart_key(code);
        }
        match code {
            KeyCode::Char('q') | KeyCode::Esc => return Some(Effect::Quit),
            KeyCode::Up | KeyCode::Char('k') => {
                self.summary_cursor = self.summary_cursor.saturating_sub(1)
            }
            KeyCode::Down | KeyCode::Char('j') => {
                self.summary_cursor = step(self.summary_cursor, 1, self.summary_rows().len())
            }
            KeyCode::Char('f') => self.next_filter(),
            KeyCode::Char('r') => return self.rerun_failed(),
            KeyCode::Char('b') => self.back_to_plan(),
            KeyCode::Char('z') if self.can_open_shell() => return Some(Effect::OpenShell),
            _ => {}
        }
        None
    }

    fn restart_key(&mut self, code: KeyCode) -> Option<Effect> {
        match code {
            KeyCode::Enter => return Some(Effect::Restart),
            KeyCode::Char('l') | KeyCode::Esc => {
                self.restart_prompt = false;
                self.message = Some("restart Windows before you use WSL".into());
            }
            _ => {}
        }
        None
    }

    pub fn restart_failed(&mut self, err: &anyhow::Error) {
        self.restart_prompt = false;
        self.message = Some(format!("could not schedule the restart: {err:#}"));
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

    fn start_plan(&mut self) -> Option<Effect> {
        if self.scanning() {
            self.message = Some("wait until the check finishes".into());
            return None;
        }
        self.request_run(RunRequest {
            args: self.plan_args(),
            expected: self.plan.selected_ids(),
        })
    }

    fn rerun_failed(&mut self) -> Option<Effect> {
        let expected = self
            .run
            .as_ref()
            .map(RunState::failed_ids)
            .unwrap_or_default();
        let args = [
            self.options.args(Purpose::Run),
            self.plan.prerelease_args(),
            vec![ONLY_FLAG.into(), Step::join_ids(&expected, ",")],
        ]
        .concat();
        self.request_run(RunRequest { args, expected })
    }

    fn request_run(&mut self, request: RunRequest) -> Option<Effect> {
        if request.expected.is_empty() {
            self.message = Some("nothing to run".into());
            return None;
        }
        if cfg!(target_os = "linux") && !self.options.dry_run() {
            return Some(Effect::ConfirmSudo(request));
        }
        Some(self.start_run(request))
    }

    pub fn sudo_refused(&mut self) {
        self.message = Some("sudo was not confirmed — run cancelled".into());
    }

    /// Shows the run, which the returned effect starts.
    pub fn start_run(&mut self, request: RunRequest) -> Effect {
        let cancel = CancelToken::new();
        self.run = Some(RunState {
            expected: request.expected,
            reports: Vec::new(),
            outcome: None,
            dry_run: self.options.dry_run(),
            follow: true,
            scroll: 0,
            whole_log: false,
            cancel: cancel.clone(),
            total: 0,
            started: Instant::now(),
            ended: None,
        });
        self.screen = Screen::Run;
        Effect::Run {
            args: request.args,
            cancel,
        }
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
        let announced = self.reports.get(index).map(|report| report.id);
        announced
            .or(self.expected.get(index).copied())
            .map_or("…", Step::id)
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

    pub fn failed_ids(&self) -> Vec<Step> {
        self.reports
            .iter()
            .filter(|report| report.failed())
            .map(|report| report.id)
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
        !self.dry_run && self.records().any(|(_, record)| record.status().changes())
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
            .map(|(_, record)| format!("{}: {}", record.tool(), record.detail()))
            .collect()
    }

    pub fn log(&self) -> Option<String> {
        let outcome = self.outcome.as_ref()?.as_ref().ok()?;
        outcome.log().map(|path| path.display().to_string())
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
            Filter::Changed => record.status().changes(),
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
