//! The state of the interactive screen. Keys and events change it, and it answers with an
//! effect if something has to happen outside of it. What the keys do is in `app/keys.rs`,
//! below this file, because it needs the private fields.

mod app_event;
mod check_request;
mod cursor;
mod effect;
mod focus;
mod keys;
mod log_view;
mod run_request;
mod screen;
mod stage;
mod summary;

use crate::options::RunMode;
use crate::options::palette::Palette;
use crate::restart::Session;
use crate::runner::{CancelToken, Outcome, StepInfo};
use crate::setup::{ActiveRun, Plan, Purpose, RunOptions};

pub use app_event::AppEvent;
pub use check_request::{CheckId, CheckRequest, CheckScope};
pub use effect::Effect;
pub use focus::Focus;
pub use log_view::{LogRange, LogView};
pub use run_request::RunRequest;
pub use screen::Screen;
pub use stage::Stage;
pub use summary::{RestartQuestion, Summary};

#[derive(Debug)]
pub struct App {
    session: Session,
    screen: Screen,
    plan: Plan,
    options: RunOptions,
    focus: Focus,
    step_cursor: usize,
    option_cursor: usize,
    /// Says why a key did nothing, until the next one.
    message: Option<String>,
    /// The latest check; events of earlier ones are ignored.
    check: CheckId,
    /// What devsetup exits with: that of the last run.
    exit_code: i32,
    /// Counts the drawn frames, for animations.
    tick: usize,
    /// The last position that the log or transcript on the screen can scroll to. It depends
    /// on the layout, so drawing reports it.
    scroll_end: usize,
}

impl App {
    /// `saved_theme` is the one the last run applied.
    #[must_use]
    pub fn new(session: Session, saved_theme: Option<&Palette>) -> Self {
        Self {
            session,
            screen: Screen::default(),
            plan: Plan::default(),
            options: RunOptions::new(saved_theme),
            focus: Focus::default(),
            step_cursor: 0,
            option_cursor: 0,
            message: None,
            check: CheckId::default(),
            exit_code: 0,
            tick: 0,
            scroll_end: 0,
        }
    }
}

// what the views show
impl App {
    #[must_use]
    pub fn session(&self) -> Session {
        self.session
    }

    #[must_use]
    pub fn screen(&self) -> &Screen {
        &self.screen
    }

    #[must_use]
    pub fn plan(&self) -> &Plan {
        &self.plan
    }

    #[must_use]
    pub fn options(&self) -> &RunOptions {
        &self.options
    }

    #[must_use]
    pub fn focus(&self) -> &Focus {
        &self.focus
    }

    #[must_use]
    pub fn step_cursor(&self) -> usize {
        self.step_cursor
    }

    #[must_use]
    pub fn option_cursor(&self) -> usize {
        self.option_cursor
    }

    #[must_use]
    pub fn cursor_step(&self) -> Option<&StepInfo> {
        self.plan.steps().get(self.step_cursor)
    }

    #[must_use]
    pub fn message(&self) -> Option<&str> {
        self.message.as_deref()
    }

    #[must_use]
    pub fn exit_code(&self) -> i32 {
        self.exit_code
    }

    #[must_use]
    pub fn tick(&self) -> usize {
        self.tick
    }

    #[must_use]
    pub fn stage(&self) -> Stage {
        match &self.screen {
            Screen::Plan | Screen::Detail { .. } if self.plan.is_checking() => Stage::Check,
            Screen::Plan | Screen::Detail { .. } => Stage::Choose,
            Screen::Run { .. } => Stage::Install,
            Screen::Summary(summary) => match summary.restart() {
                RestartQuestion::Open => Stage::Restart,
                RestartQuestion::Settled => Stage::Done,
            },
        }
    }

    /// The options plus the switched-off steps, as the command line would spell them.
    #[must_use]
    pub fn plan_args(&self) -> Vec<String> {
        [self.run_args(), self.plan.selection_args()].concat()
    }

    /// The options for a run, whichever steps it has.
    fn run_args(&self) -> Vec<String> {
        [self.options.args(Purpose::Run), self.plan.prerelease_args()].concat()
    }
}

// what the event loop reports
impl App {
    pub fn advance_tick(&mut self) {
        self.tick = self.tick.wrapping_add(1);
    }

    /// The screen was drawn, and what scrolls on it ends at `scroll_end`.
    pub fn drawn(&mut self, scroll_end: usize) {
        self.scroll_end = scroll_end;
    }

    pub fn apply(&mut self, event: AppEvent) {
        match event {
            AppEvent::Listed { id, result } if id == self.check => self.plan.listed(result),
            AppEvent::Check { id, event } if id == self.check => self.plan.check_reported(event),
            AppEvent::Checked { id, result } if id == self.check => {
                self.plan.check_ended(result.map(drop));
            }
            AppEvent::Listed { .. } | AppEvent::Check { .. } | AppEvent::Checked { .. } => {}
            AppEvent::Run(event) => {
                if let Screen::Run { run, .. } = &mut self.screen {
                    run.absorb(event);
                }
            }
            AppEvent::RunDone(result) => self.run_done(result),
        }
    }

    fn run_done(&mut self, result: Result<Outcome, String>) {
        self.screen = match std::mem::take(&mut self.screen) {
            Screen::Run { run, .. } => {
                let run = run.finish(result);
                self.exit_code = run.exit_code();
                Screen::Summary(Summary::new(run))
            }
            other @ (Screen::Plan | Screen::Detail { .. } | Screen::Summary(_)) => other,
        };
    }

    /// A run changed the machine, so the last check no longer says what the steps would do.
    pub fn mark_unchecked(&mut self) {
        self.plan.forget_check();
    }

    pub fn sudo_refused(&mut self) {
        self.message = Some("sudo was not confirmed — run cancelled".into());
    }

    pub fn restart_failed(&mut self, err: &anyhow::Error) {
        if let Screen::Summary(summary) = &mut self.screen {
            summary.settle_restart();
        }
        self.message = Some(format!("could not schedule the restart: {err:#}"));
    }
}

// checks and runs
impl App {
    /// Lists the steps without checking them, so the plan has rows before the first check.
    pub fn list_steps(&mut self) -> Effect {
        self.plan.forget_check();
        self.request_check(CheckScope::ListOnly)
    }

    /// Checks what each step would do; only ever started by the user, and one at a time.
    fn check_steps(&mut self) -> Option<Effect> {
        if self.plan.is_checking() {
            self.message = Some("wait until the current check or run finishes".into());
            return None;
        }
        self.plan.start_check();
        Some(self.request_check(CheckScope::DryRun))
    }

    fn request_check(&mut self, scope: CheckScope) -> Effect {
        self.check = self.check.next();
        let args = [
            self.options.args(Purpose::Check),
            self.plan.prerelease_args(),
        ]
        .concat();
        Effect::Check(CheckRequest::new(self.check, args, scope))
    }

    /// apt and chsh need the sudo password, which the live screen could not take.
    fn request_run(&mut self, request: RunRequest) -> Option<Effect> {
        if request.is_empty() {
            self.message = Some("nothing to run".into());
            return None;
        }
        if cfg!(target_os = "linux") && self.options.mode() == RunMode::Apply {
            return Some(Effect::ConfirmSudo(request));
        }
        Some(self.start_run(request))
    }

    /// Shows the run, which the returned effect starts.
    pub fn start_run(&mut self, request: RunRequest) -> Effect {
        let (args, expected) = request.into_parts();
        let cancel = CancelToken::new();
        let run = ActiveRun::new(expected, self.options.mode(), cancel.clone());
        self.screen = Screen::Run {
            run,
            log: LogView::default(),
        };
        Effect::Run { args, cancel }
    }
}
