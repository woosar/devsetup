use std::ops::ControlFlow;
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::Duration;

use anyhow::Result;
use ratatui::DefaultTerminal;
use ratatui::crossterm::event::{self, Event as TerminalEvent, KeyEvent, KeyEventKind};

use crate::options::saved_theme;
use crate::restart::Session;
use crate::system::Environment;
use crate::tui::app::{App, AppEvent, Effect};
use crate::tui::terminal::{handover, worker};
use crate::tui::views;

const TICK: Duration = Duration::from_millis(100);

pub fn run(session: Session, env: Environment) -> Result<i32> {
    let app = App::new(session, saved_theme(&env));
    let mut event_loop = EventLoop::new(app, env);
    let result = event_loop.run();
    ratatui::restore();
    result?;
    Ok(event_loop.app.exit_code())
}

/// The terminal with the state it shows, and the channel on which the worker threads report.
struct EventLoop {
    app: App,
    env: Environment,
    terminal: DefaultTerminal,
    events: Sender<AppEvent>,
    received: Receiver<AppEvent>,
}

impl EventLoop {
    fn new(app: App, env: Environment) -> Self {
        let (events, received) = mpsc::channel();
        Self {
            app,
            env,
            terminal: ratatui::init(),
            events,
            received,
        }
    }

    fn run(&mut self) -> Result<()> {
        let listing = self.app.list_steps();
        let mut next = self.carry_out(listing);
        while next.is_continue() {
            let mut scroll_end = 0;
            self.terminal
                .draw(|frame| scroll_end = views::draw(frame, &self.app))?;
            self.app.drawn(scroll_end);
            let effect = next_key()?.and_then(|key| self.app.handle_key(key));
            while let Ok(event) = self.received.try_recv() {
                self.app.apply(event);
            }
            self.app.advance_tick();
            if let Some(effect) = effect {
                next = self.carry_out(effect);
            }
        }
        Ok(())
    }

    /// Breaks when devsetup should end.
    fn carry_out(&mut self, effect: Effect) -> ControlFlow<()> {
        match effect {
            Effect::Check(request) => {
                worker::start_check(request, self.env.clone(), self.events.clone());
            }
            Effect::Run { args, cancel } => {
                worker::start_run(args, cancel, self.env.clone(), self.events.clone());
            }
            Effect::ConfirmSudo(request) => {
                if self.with_terminal(|_| handover::confirm_sudo()) {
                    let run = self.app.start_run(request);
                    return self.carry_out(run);
                }
                self.app.sudo_refused();
            }
            Effect::RunPlain(args) => {
                self.with_terminal(|env| handover::run_plain(args, env));
                self.app.mark_unchecked();
            }
            Effect::OpenShell => {
                self.with_terminal(handover::open_shell);
                return ControlFlow::Break(());
            }
            Effect::Restart => match self.with_terminal(handover::restart) {
                Ok(()) => return ControlFlow::Break(()),
                Err(err) => self.app.restart_failed(&err),
            },
            Effect::Quit => return ControlFlow::Break(()),
        }
        ControlFlow::Continue(())
    }

    /// Hands the real terminal to `work` and takes it back afterwards.
    fn with_terminal<T>(&mut self, work: impl FnOnce(&Environment) -> T) -> T {
        ratatui::restore();
        let result = work(&self.env);
        self.terminal = ratatui::init();
        result
    }
}

fn next_key() -> Result<Option<KeyEvent>> {
    if !event::poll(TICK)? {
        return Ok(None);
    }
    match event::read()? {
        TerminalEvent::Key(key) if key.kind == KeyEventKind::Press => Ok(Some(key)),
        _ => Ok(None),
    }
}
