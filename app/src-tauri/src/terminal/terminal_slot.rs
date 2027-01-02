use std::process::Command;

use anyhow::Result;
use tauri::ipc::{Channel, InvokeResponseBody};

use crate::terminal::{Terminal, TerminalId, TerminalJob, TerminalSize};

/// The place for the one terminal of the app.
#[derive(Debug, Default)]
pub struct TerminalSlot {
    terminal: Option<Terminal>,
    latest: TerminalId,
    /// The next terminal starts with the size of the last one.
    size: TerminalSize,
}

impl TerminalSlot {
    /// Starts `command` in place of what was there. `on_end` gets the exit code.
    pub fn open(
        &mut self,
        job: TerminalJob,
        command: &Command,
        on_end: impl FnOnce(TerminalId, u32) + Send + 'static,
    ) -> Result<()> {
        self.close();
        self.latest = self.latest.next();
        let id = self.latest;
        self.terminal = Some(Terminal::start(id, job, command, self.size, move |code| {
            on_end(id, code);
        })?);
        Ok(())
    }

    /// Ends what still runs.
    pub fn close(&mut self) {
        self.terminal = None;
    }

    /// The program in terminal `id` ended, which may have been replaced already.
    pub fn ended(&mut self, id: TerminalId, code: u32) {
        if let Some(terminal) = self.terminal.as_mut().filter(|open| open.id() == id) {
            terminal.ended(code);
        }
    }

    #[must_use]
    pub fn terminal(&self) -> Option<&Terminal> {
        self.terminal.as_ref()
    }

    /// Whether closing the terminal would interrupt something.
    #[must_use]
    pub fn is_busy(&self) -> bool {
        self.terminal.as_ref().is_some_and(Terminal::is_busy)
    }

    /// Whether a run of devsetup goes on in it.
    #[must_use]
    pub fn has_run(&self) -> bool {
        self.terminal
            .as_ref()
            .is_some_and(|terminal| match terminal.job() {
                TerminalJob::Run(_) => terminal.is_busy(),
                TerminalJob::Shell => false,
            })
    }

    pub fn connect(&mut self, window: Channel<InvokeResponseBody>, size: TerminalSize) {
        self.resize(size);
        if let Some(terminal) = &self.terminal {
            terminal.connect(window);
        }
    }

    pub fn resize(&mut self, size: TerminalSize) {
        self.size = size;
        if let Some(terminal) = &self.terminal {
            terminal.resize(size);
        }
    }
}
