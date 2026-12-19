use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;
use std::sync::{Mutex, MutexGuard};

use anyhow::Result;

use crate::output::{Event, LineKind, RunLog};
use crate::system::clean_lines;

/// Where a run's output goes, besides its log.
#[derive(Debug)]
pub enum OutputTarget {
    Console,
    /// A screen that draws the events itself.
    Channel(Sender<Event>),
}

/// The output of one run: its target and its log. `Reporter` and `Programs` share it, and
/// the threads that read a program's output write to it at the same time.
#[derive(Debug)]
pub struct Output {
    target: OutputTarget,
    /// `None` while the run writes no log.
    log: Mutex<Option<RunLog>>,
}

impl Output {
    pub fn new(target: OutputTarget) -> Self {
        Self {
            target,
            log: Mutex::new(None),
        }
    }

    /// Whether a screen draws the output instead of the console.
    #[must_use]
    pub fn on_screen(&self) -> bool {
        match self.target {
            OutputTarget::Console => false,
            OutputTarget::Channel(_) => true,
        }
    }

    /// Prints `text` on the console, or sends `event` to the screen. Lines without an event
    /// only exist on the console.
    pub fn show(&self, event: Option<Event>, text: &str) {
        match (&self.target, event) {
            (OutputTarget::Console, _) => println!("{text}"),
            (OutputTarget::Channel(_), Some(event)) => self.publish(event),
            (OutputTarget::Channel(_), None) => {}
        }
    }

    /// Sends `event` to the screen; the console has no use for it.
    pub fn publish(&self, event: Event) {
        match &self.target {
            OutputTarget::Console => {}
            // The screen may be gone already; the run still finishes.
            OutputTarget::Channel(events) => drop(events.send(event)),
        }
    }

    /// Writes the run log to `path` from now on, starting with `header`.
    pub fn start_log(&self, path: &Path, header: &str) -> Result<()> {
        let log = RunLog::create(path, header)?;
        *self.log() = Some(log);
        Ok(())
    }

    pub fn log_path(&self) -> Option<PathBuf> {
        self.log().as_ref().map(|log| log.path().to_path_buf())
    }

    /// Appends one timestamped line to the run log. A failing log is switched off rather than
    /// failing the run: the log is a record of the work, not part of it.
    pub fn log_line(&self, text: &str) {
        let mut current = self.log();
        let Some(log) = current.as_mut() else {
            return;
        };
        if let Err(err) = log.write_line(text) {
            eprintln!(
                "warning: writing the log {} failed ({err}); logging disabled",
                log.path().display()
            );
            *current = None;
        }
    }

    /// Logs one line of a program's output and sends it to the screen. For progress bars
    /// redrawn with `\r`, only the final state is kept.
    pub fn program_line(&self, bytes: &[u8]) {
        let text = String::from_utf8_lossy(bytes);
        let text = text.trim_end_matches(['\n', '\r']);
        let last = text.rsplit('\r').next().unwrap_or_default();
        for line in clean_lines(last) {
            self.log_line(&format!("      | {line}"));
            self.publish(Event::Line {
                kind: LineKind::Output,
                text: line,
            });
        }
    }

    fn log(&self) -> MutexGuard<'_, Option<RunLog>> {
        self.log.lock().unwrap_or_else(|poison| poison.into_inner())
    }
}
