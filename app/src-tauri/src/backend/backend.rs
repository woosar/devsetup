use std::sync::{Arc, Mutex, MutexGuard, mpsc};
use std::thread;

use anyhow::{Result, anyhow};
use devsetup::{
    CancelToken, CliArgs, Environment, Event, OptionScope, Outcome, OutputLine, OutputTarget,
    Platform, ResumeIn, RunMode, Session, execute, listing, restart, saved_theme,
};
use tauri::ipc::Channel;

use crate::backend::batches::Batches;
use crate::backend::sudo::{self, Password};
use crate::backend::updates::{Updates, lines};
use crate::dto::{OptionEdit, RunStart, Source, Update};
use crate::workspace::{CheckRequest, Phase, RunRequest, RunScope, Support, Workspace};

/// The state of the app with everything that changes it. Clones share the state, so each
/// thread has its own.
#[derive(Debug, Clone)]
pub struct Backend {
    env: Environment,
    shared: Arc<Mutex<Shared>>,
}

#[derive(Debug)]
struct Shared {
    workspace: Workspace,
    /// Next to the state, so that the window learns of changes in the order they happened.
    updates: Updates,
    /// The run that starts once the user gave the password.
    waiting: Option<RunRequest>,
}

impl Backend {
    #[must_use]
    pub fn new(session: Session, env: Environment) -> Self {
        let support = match Platform::detect(&env) {
            Ok(_) => Support::Supported,
            Err(reason) => Support::Unsupported(format!("{reason:#}")),
        };
        let workspace = Workspace::new(session, support, saved_theme(&env));
        Self {
            env,
            shared: Arc::new(Mutex::new(Shared {
                workspace,
                updates: Updates::default(),
                waiting: None,
            })),
        }
    }

    /// Lists the steps and checks them right away.
    pub fn start(&self) {
        let is_supported = *self.lock().workspace.support() == Support::Supported;
        if is_supported {
            self.list();
            // Nothing else runs yet, so it can't be refused.
            let _ = self.check();
        }
    }

    pub fn connect(&self, window: Channel<Update>) {
        let mut shared = self.lock();
        let Shared {
            workspace, updates, ..
        } = &mut *shared;
        updates.connect(window, workspace);
    }

    /// Changes the state and shows the window what came of it.
    pub fn change<T>(&self, change: impl FnOnce(&mut Workspace) -> T) -> T {
        let mut shared = self.lock();
        let result = change(&mut shared.workspace);
        shared.updates.send_workspace(&shared.workspace);
        result
    }

    /// Whether closing the window has to be confirmed. If so, the window is told to ask.
    #[must_use]
    pub fn asks_before_closing(&self) -> bool {
        let shared = self.lock();
        let asks = shared.workspace.is_running() && shared.updates.is_connected();
        if asks {
            shared.updates.send(Update::CloseRequested);
        }
        asks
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
        let request = self.change(Workspace::request_check)?;
        self.start_check(request);
        Ok(())
    }

    fn start_check(&self, request: CheckRequest) {
        self.lock().updates.send(Update::LinesCleared {
            source: Source::Check,
        });
        let backend = self.clone();
        thread::spawn(move || {
            let id = request.id();
            let args = [request.args(), &["--dry-run".into(), "--no-log".into()]].concat();
            let result = backend.stream(
                Source::Check,
                |workspace, event| workspace.check_reported(id, event),
                |target| execute(cli_args(args)?, &backend.env, target, &CancelToken::new()),
            );
            backend.change(|workspace| workspace.checked(id, result.map(drop)));
        });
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

    fn start_run(&self, request: RunRequest) -> Result<(), String> {
        let cancel = {
            let mut shared = self.lock();
            let cancel = shared.workspace.start_run(&request)?;
            shared.updates.send(Update::LinesCleared {
                source: Source::Run,
            });
            shared.updates.send_workspace(&shared.workspace);
            cancel
        };
        let backend = self.clone();
        thread::spawn(move || {
            let result = backend.stream(Source::Run, Workspace::run_reported, |target| {
                let args = cli_args(request.args().to_vec())?;
                execute(args, &backend.env, target, &cancel)
            });
            backend.change(|workspace| workspace.run_ended(result));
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
        shared.updates.send_workspace(&shared.workspace);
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
