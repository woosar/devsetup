use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard, mpsc};
use std::thread;
use std::time::{Duration, SystemTime};

use anyhow::{Result, anyhow};
use devsetup::{
    CancelToken, CheckState, CliArgs, Environment, Event, OptionScope, Outcome, OutputLine,
    OutputTarget, Platform, ResumeIn, RunMode, Session, Step, execute, listing, restart,
    saved_theme,
};
use tauri::ipc::{Channel, InvokeResponseBody};

use crate::backend::batches::Batches;
use crate::backend::signals::{Signal, Signals};
use crate::backend::sudo::{self, Password};
use crate::backend::updates::{Updates, lines};
use crate::dto::{
    IfBusy, Interrupted, OptionEdit, RunStart, Source, TerminalAnswer, TerminalDto, TerminalJobDto,
    Update,
};
use crate::storage::Store;
use crate::terminal::{TerminalId, TerminalJob, TerminalSize, TerminalSlot};
use crate::tracking::{Activity, CheckInterval, KnownTools, Overview, Schedule, ToolStatus};
use crate::workspace::{
    CheckRequest, Phase, RunRequest, RunScope, Support, TerminalRun, Workspace,
};

/// How often the app looks whether a background check is due.
const SCHEDULE_TICK: Duration = Duration::from_secs(60);

/// Why nothing else can start.
const WAITING: &str = "a run is waiting for your password";

/// The state of the app with everything that changes it. Clones share the state, so each
/// thread has its own.
#[derive(Debug, Clone)]
pub struct Backend {
    env: Environment,
    store: Store,
    shared: Arc<Mutex<Shared>>,
}

#[derive(Debug)]
struct Shared {
    workspace: Workspace,
    /// Next to the state, so that the window learns of changes in the order they happened.
    updates: Updates,
    /// The run that starts once the user gave the password.
    waiting: Option<RunRequest>,
    known: KnownTools,
    schedule: Schedule,
    signals: Signals,
    terminal: TerminalSlot,
}

/// How the app opens.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Opening {
    InWindow,
    /// Hidden, as at the sign-in.
    InTray,
}

impl Shared {
    /// Shows the state everywhere.
    fn publish(&mut self) {
        self.updates.send_workspace(&self.workspace);
        let overview = Overview::new(
            &self.known,
            &self.workspace.plan().selected(),
            activity(&self.workspace),
        );
        self.signals.show(overview);
    }

    /// Shows which terminal there is, and what that means for the plan.
    fn publish_terminal(&mut self) {
        self.updates.send(Update::Terminal {
            terminal: self.terminal.terminal().map(TerminalDto::from),
        });
        self.publish();
    }

    fn close_terminal(&mut self) {
        if self.terminal.has_run() {
            self.workspace.terminal_run_ended();
        }
        self.terminal.close();
    }

    /// What quitting now would cut short.
    fn interrupted(&self) -> Option<Interrupted> {
        if self.workspace.is_running() {
            Some(Interrupted::Run)
        } else if self.terminal.is_busy() {
            Some(Interrupted::Terminal)
        } else {
            None
        }
    }

    /// Takes over what a check found, unless it failed.
    fn remember_check(&mut self) {
        let plan = self.workspace.plan();
        if *plan.check() != CheckState::Done {
            return;
        }
        let reports = plan.steps().iter().filter_map(|step| plan.report(step));
        let news = self
            .known
            .checked(SystemTime::now(), reports, &plan.selected());
        if !news.is_empty() {
            self.signals.send(Signal::News(news));
        }
    }

    /// Takes over what a run changed.
    fn remember_run(&mut self) {
        match self.workspace.phase() {
            Phase::Finished(results) => match results.mode() {
                RunMode::Apply => self.known.ran(results.run().reports().iter()),
                RunMode::DryRun => {}
            },
            Phase::Planning | Phase::Running { .. } => {}
        }
    }

    /// The selected steps that have an update.
    fn steps_to_update(&self) -> Vec<Step> {
        let selected = self.workspace.plan().selected();
        let updates = self.known.updates(&selected);
        selected
            .into_iter()
            .filter(|step| updates.iter().map(ToolStatus::step).any(|id| id == *step))
            .collect()
    }
}

impl Backend {
    #[must_use]
    pub fn new(session: Session, env: Environment) -> Self {
        let support = match Platform::detect(&env) {
            Ok(_) => Support::Supported,
            Err(reason) => Support::Unsupported(format!("{reason:#}")),
        };
        let workspace = Workspace::new(session, support, saved_theme(&env));
        let store = Store::new(&env);
        let known = store.known_tools();
        let schedule = Schedule::new(store.check_interval());
        Self {
            env,
            store,
            shared: Arc::new(Mutex::new(Shared {
                workspace,
                updates: Updates::default(),
                waiting: None,
                known,
                schedule,
                signals: Signals::default(),
                terminal: TerminalSlot::default(),
            })),
        }
    }

    /// Lists the steps and checks them right away, then again whenever a check is due. Hidden
    /// in the tray, the first one is a background check too, so it can be switched off.
    pub fn start(&self, opening: Opening) {
        let is_supported = *self.lock().workspace.support() == Support::Supported;
        if !is_supported {
            return;
        }
        self.list();
        match opening {
            // Nothing else runs yet, so it can't be refused.
            Opening::InWindow => drop(self.check()),
            Opening::InTray => self.check_if_due(),
        }
        let backend = self.clone();
        thread::spawn(move || {
            loop {
                thread::sleep(SCHEDULE_TICK);
                backend.check_if_due();
            }
        });
    }

    pub fn connect(&self, window: Channel<Update>) {
        let mut shared = self.lock();
        // A window that just opened has no password dialog, so nobody could answer it.
        shared.waiting = None;
        let Shared {
            workspace, updates, ..
        } = &mut *shared;
        updates.connect(window, workspace);
        shared.publish_terminal();
    }

    /// Changes the state and shows the window what came of it.
    pub fn change<T>(&self, change: impl FnOnce(&mut Workspace) -> T) -> T {
        let mut shared = self.lock();
        let result = change(&mut shared.workspace);
        shared.publish();
        result
    }

    /// What the tray has to know, from now on. There is one listener.
    #[must_use]
    pub fn signals(&self) -> mpsc::Receiver<Signal> {
        let (sender, receiver) = mpsc::channel();
        let mut shared = self.lock();
        shared.signals = Signals::to(sender);
        shared.publish();
        receiver
    }

    /// Whether ending the app has to be confirmed. If so, the window is told to ask.
    #[must_use]
    pub fn asks_before_closing(&self) -> bool {
        let shared = self.lock();
        match shared.interrupted() {
            Some(interrupts) if shared.updates.is_connected() => {
                shared.updates.send(Update::CloseRequested { interrupts });
                true
            }
            Some(_) | None => false,
        }
    }

    fn lock(&self) -> MutexGuard<'_, Shared> {
        self.shared
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
    }
}

// listing and checking the steps
impl Backend {
    fn list(&self) {
        let request = self.change(Workspace::request_listing);
        let backend = self.clone();
        thread::spawn(move || {
            let result = cli_args(request.args().to_vec())
                .and_then(|args| listing(args, &backend.env))
                .map_err(|err| format!("{err:#}"));
            backend.change(|workspace| workspace.listed(request.id(), result));
        });
    }

    pub fn check(&self) -> Result<(), String> {
        if self.lock().waiting.is_some() {
            return Err(WAITING.into());
        }
        let request = self.change(Workspace::request_check)?;
        self.start_check(request);
        Ok(())
    }

    /// A check that was asked for in the tray, where a refusal has no other place to show.
    pub fn check_from_tray(&self) {
        if let Err(reason) = self.check() {
            self.lock().updates.send(Update::Refused { reason });
        }
    }

    fn check_if_due(&self) {
        let is_due = self.lock().schedule.is_due(SystemTime::now());
        if is_due {
            // Refused during a check or a run, also in the terminal, and while one waits for the
            // password. It stays due, so the next tick tries again.
            let _ = self.check();
        }
    }

    #[must_use]
    pub fn check_interval(&self) -> CheckInterval {
        self.lock().schedule.interval()
    }

    pub fn set_check_interval(&self, interval: CheckInterval) -> Result<(), String> {
        self.store
            .save_check_interval(interval)
            .map_err(|err| format!("{err:#}"))?;
        self.lock().schedule.set_interval(interval);
        Ok(())
    }

    fn start_check(&self, request: CheckRequest) {
        {
            let mut shared = self.lock();
            shared.schedule.check_started(SystemTime::now());
            shared.updates.send(Update::LinesCleared {
                source: Source::Check,
            });
        }
        let backend = self.clone();
        thread::spawn(move || {
            let id = request.id();
            let args = [request.args(), &["--dry-run".into(), "--no-log".into()]].concat();
            let result = backend.stream(
                Source::Check,
                |workspace, event| workspace.check_reported(id, event),
                |target| execute(cli_args(args)?, &backend.env, target, &CancelToken::new()),
            );
            backend.remember(|shared| {
                shared.workspace.checked(id, result.map(drop));
                shared.remember_check();
            });
        });
    }

    /// Ends a check or a run with `end`, shows what came of it and keeps it for the next start.
    fn remember(&self, end: impl FnOnce(&mut Shared)) {
        let known = {
            let mut shared = self.lock();
            end(&mut shared);
            shared.publish();
            shared.known.clone()
        };
        // Without the file, the next start only shows less until its first check.
        let _ = self.store.save_known_tools(&known);
    }

    pub fn change_option(&self, option: &str, edit: OptionEdit) -> Result<(), String> {
        let scope =
            self.change(|workspace| workspace.change_option(option, |option| edit.apply(option)))?;
        match scope {
            OptionScope::CheckAndRun => self.list(),
            OptionScope::RunOnly => {}
        }
        Ok(())
    }
}

// the run and its results
impl Backend {
    /// Starts the run, unless Linux needs the password for sudo first.
    pub fn request_run(&self, scope: RunScope) -> Result<RunStart, String> {
        let request = self.lock().workspace.request_run(scope)?;
        self.start_or_ask(request)
    }

    /// Updates the selected steps that have an update. It was asked for in the tray, so the
    /// window learns what it has to ask or say.
    pub fn update_from_tray(&self) {
        let request = {
            let shared = self.lock();
            shared.workspace.request_update(&shared.steps_to_update())
        };
        let answer = match request.and_then(|request| self.start_or_ask(request)) {
            Ok(RunStart::Started) => return,
            Ok(RunStart::PasswordNeeded) => Update::PasswordNeeded,
            Err(reason) => Update::Refused { reason },
        };
        self.lock().updates.send(answer);
    }

    fn start_or_ask(&self, request: RunRequest) -> Result<RunStart, String> {
        if cfg!(target_os = "linux") && request.mode() == RunMode::Apply && sudo::needs_password() {
            self.lock().waiting = Some(request);
            return Ok(RunStart::PasswordNeeded);
        }
        self.start_run(request)?;
        Ok(RunStart::Started)
    }

    pub fn confirm_password(&self, password: &Password) -> Result<(), String> {
        sudo::confirm(password)?;
        let waiting = self.lock().waiting.take();
        waiting.map_or(Ok(()), |request| self.start_run(request))
    }

    /// The user doesn't give the password, so the run that waits for it is off.
    pub fn refuse_password(&self) {
        self.lock().waiting = None;
    }

    fn start_run(&self, request: RunRequest) -> Result<(), String> {
        let cancel = {
            let mut shared = self.lock();
            let cancel = shared.workspace.start_run(&request)?;
            shared.updates.send(Update::LinesCleared {
                source: Source::Run,
            });
            shared.publish();
            cancel
        };
        let backend = self.clone();
        thread::spawn(move || {
            let result = backend.stream(Source::Run, Workspace::run_reported, |target| {
                let args = cli_args(request.args().to_vec())?;
                execute(args, &backend.env, target, &cancel)
            });
            backend.remember(|shared| {
                shared.workspace.run_ended(result);
                shared.remember_run();
            });
        });
        Ok(())
    }

    pub fn back_to_plan(&self) {
        if let Some(request) = self.change(Workspace::back_to_plan) {
            self.start_check(request);
        }
    }

    pub fn open_log(&self) -> Result<(), String> {
        let log = match self.lock().workspace.phase() {
            Phase::Finished(results) => results.run().log().map(|log| log.to_path_buf()),
            Phase::Planning | Phase::Running { .. } => None,
        };
        let log = log.ok_or("the run wrote no log")?;
        tauri_plugin_opener::open_path(&log, None::<&str>)
            .map_err(|err| format!("cannot open {}: {err}", log.display()))
    }

    /// Restarts Windows in a moment; the app opens again after the sign-in.
    pub fn restart_windows(&self) -> Result<(), String> {
        let is_scheduled = restart(&self.env, ResumeIn::OwnWindow);
        self.change(|workspace| match &is_scheduled {
            Ok(()) => workspace.restart_scheduled(),
            Err(_) => workspace.postpone_restart(),
        });
        is_scheduled.map_err(|err| format!("could not schedule the restart: {err:#}"))
    }

    /// Runs `work` and reports its output while it goes on. Returns after the last event was
    /// reported, so the result never overtakes the output before it.
    fn stream(
        &self,
        source: Source,
        report: impl Fn(&mut Workspace, Event) + Send,
        work: impl FnOnce(OutputTarget) -> Result<Outcome>,
    ) -> Result<Outcome, String> {
        let (events, received) = mpsc::channel();
        thread::scope(|scope| {
            // Ends once the work is over, because its output owns the only sender.
            scope.spawn(move || {
                let mut step = None;
                for batch in Batches::new(received) {
                    self.report(source, &report, batch, &mut step);
                }
            });
            work(OutputTarget::Channel(events)).map_err(|err| format!("{err:#}"))
        })
    }

    /// `step` is the one the events belong to, which lasts from one batch to the next.
    fn report(
        &self,
        source: Source,
        report: &impl Fn(&mut Workspace, Event),
        batch: Vec<Event>,
        step: &mut Option<&'static str>,
    ) {
        let printed = printed_lines(&batch, step);
        let mut shared = self.lock();
        for event in batch {
            report(&mut shared.workspace, event);
        }
        for (step, printed) in printed {
            shared.updates.send(Update::Lines {
                source,
                step,
                lines: lines(&printed),
            });
        }
        shared.publish();
    }
}

// the terminal at the bottom of the window
impl Backend {
    /// Starts `job` in the terminal, in place of what was there.
    pub fn open_terminal(
        &self,
        job: TerminalJobDto,
        if_busy: IfBusy,
    ) -> Result<TerminalAnswer, String> {
        let mut shared = self.lock();
        let job = match job {
            TerminalJobDto::Run if shared.waiting.is_some() => return Err(WAITING.into()),
            TerminalJobDto::Run => TerminalJob::Run(shared.workspace.request_terminal_run()?),
            TerminalJobDto::Shell => TerminalJob::Shell,
        };
        if if_busy == IfBusy::Ask && shared.terminal.is_busy() {
            return Ok(TerminalAnswer::Busy);
        }
        shared.close_terminal();
        let app = std::env::current_exe().ok();
        let command = job.command(&self.env, app.as_deref().and_then(Path::parent));
        let backend = self.clone();
        let started = shared.terminal.open(job, &command, move |id, code| {
            backend.terminal_ended(id, code)
        });
        if started.is_ok() && shared.terminal.has_run() {
            shared.workspace.terminal_run_started();
        }
        shared.publish_terminal();
        started
            .map(|()| TerminalAnswer::Done)
            .map_err(|err| format!("{err:#}"))
    }

    pub fn close_terminal(&self, if_busy: IfBusy) -> TerminalAnswer {
        let mut shared = self.lock();
        if if_busy == IfBusy::Ask && shared.terminal.is_busy() {
            return TerminalAnswer::Busy;
        }
        shared.close_terminal();
        shared.publish_terminal();
        TerminalAnswer::Done
    }

    fn terminal_ended(&self, id: TerminalId, code: u32) {
        let mut shared = self.lock();
        shared.terminal.ended(id, code);
        // A terminal that took the place of this one can have a run of its own.
        if !shared.terminal.has_run() {
            shared.workspace.terminal_run_ended();
        }
        shared.publish_terminal();
    }

    /// Sends `output` what the terminal printed so far, and everything from now on.
    pub fn connect_terminal(&self, output: Channel<InvokeResponseBody>, size: TerminalSize) {
        self.lock().terminal.connect(output, size);
    }

    pub fn resize_terminal(&self, size: TerminalSize) {
        self.lock().terminal.resize(size);
    }

    pub fn type_in_terminal(&self, text: String) {
        if let Some(terminal) = self.lock().terminal.terminal() {
            terminal.type_text(text);
        }
    }

    pub fn terminal_drawn(&self, bytes: usize) {
        if let Some(terminal) = self.lock().terminal.terminal() {
            terminal.drawn(bytes);
        }
    }
}

fn activity(workspace: &Workspace) -> Activity {
    if workspace.is_running() || workspace.terminal_run() == TerminalRun::Live {
        Activity::Running
    } else if workspace.plan().is_checking() {
        Activity::Checking
    } else {
        Activity::Idle
    }
}

/// The lines in `batch` by step. Lines before the first step belong to none, as in the reports.
fn printed_lines(
    batch: &[Event],
    step: &mut Option<&'static str>,
) -> Vec<(&'static str, Vec<OutputLine>)> {
    let mut printed: Vec<(&'static str, Vec<OutputLine>)> = Vec::new();
    for event in batch {
        match event {
            Event::Step { id, .. } => *step = Some(id.id()),
            Event::Line { kind, text } => {
                let Some(step) = *step else { continue };
                let line = OutputLine::new(*kind, text.clone());
                match printed.last_mut().filter(|(latest, _)| *latest == step) {
                    Some((_, lines)) => lines.push(line),
                    None => printed.push((step, vec![line])),
                }
            }
            Event::Record(_) => {}
        }
    }
    printed
}

/// `args` as devsetup's own command line would parse them.
fn cli_args(args: Vec<String>) -> Result<CliArgs> {
    CliArgs::parse(args)?.ok_or_else(|| anyhow!("unexpected --help"))
}
