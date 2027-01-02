use std::fmt;
use std::io::{Read, Write};
use std::process::Command;
use std::sync::{Arc, mpsc};
use std::thread;

use anyhow::{Context as _, Result};
use portable_pty::{ChildKiller, CommandBuilder, MasterPty, native_pty_system};
use tauri::ipc::{Channel, InvokeResponseBody};

use crate::terminal::output::Output;
use crate::terminal::{TerminalId, TerminalJob, TerminalSize};

/// A program in a pseudo terminal. Dropping it ends the program.
pub struct Terminal {
    id: TerminalId,
    job: TerminalJob,
    state: TerminalState,
    /// Tells a shell that waits for a command from one that runs something.
    process: Option<u32>,
    pty: Box<dyn MasterPty + Send>,
    killer: Box<dyn ChildKiller + Send + Sync>,
    /// What the user types, for the thread that hands it to the program.
    input: mpsc::Sender<Vec<u8>>,
    output: Arc<Output>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TerminalState {
    Running,
    /// With the exit code.
    Ended(u32),
}

/// By hand, because the pseudo terminal has none.
impl fmt::Debug for Terminal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Terminal")
            .field("id", &self.id)
            .field("job", &self.job)
            .field("state", &self.state)
            .finish_non_exhaustive()
    }
}

impl Terminal {
    /// Starts `command`, which does `job`. `on_end` gets the exit code, on a thread of its own.
    pub fn start(
        id: TerminalId,
        job: TerminalJob,
        command: &Command,
        size: TerminalSize,
        on_end: impl FnOnce(u32) + Send + 'static,
    ) -> Result<Self> {
        let pair = native_pty_system()
            .openpty(size.into())
            .context("cannot open a terminal")?;
        let mut child = pair
            .slave
            .spawn_command(in_terminal(command))
            .with_context(|| format!("cannot start {}", command.get_program().display()))?;
        // Only the program holds this end now, so the output ends with it.
        drop(pair.slave);

        let output = Arc::new(Output::default());
        let reader = pair.master.try_clone_reader()?;
        let writer = pair.master.take_writer()?;
        let (input, typed) = mpsc::channel();
        let printed = Arc::clone(&output);
        thread::spawn(move || print_all(reader, &printed));
        thread::spawn(move || type_all(writer, typed));

        let killer = child.clone_killer();
        let process = child.process_id();
        thread::spawn(move || on_end(child.wait().map_or(1, |status| status.exit_code())));
        Ok(Self {
            id,
            job,
            state: TerminalState::Running,
            process,
            pty: pair.master,
            killer,
            input,
            output,
        })
    }

    #[must_use]
    pub fn id(&self) -> TerminalId {
        self.id
    }

    #[must_use]
    pub fn job(&self) -> &TerminalJob {
        &self.job
    }

    #[must_use]
    pub fn state(&self) -> TerminalState {
        self.state
    }

    /// Whether closing it would interrupt something. A shell that waits for a command isn't
    /// busy.
    #[must_use]
    pub fn is_busy(&self) -> bool {
        match (self.state, &self.job) {
            (TerminalState::Ended(_), _) => false,
            (TerminalState::Running, TerminalJob::Run(_)) => true,
            (TerminalState::Running, TerminalJob::Shell) => self.shell_runs_something(),
        }
    }

    /// Whether another program than the shell has the terminal.
    #[cfg(unix)]
    fn shell_runs_something(&self) -> bool {
        let in_front = self
            .pty
            .process_group_leader()
            .and_then(|leader| u32::try_from(leader).ok());
        in_front.is_none() || in_front != self.process
    }

    /// Windows doesn't tell, so an open shell always counts.
    #[cfg(not(unix))]
    fn shell_runs_something(&self) -> bool {
        self.process.is_some()
    }

    pub fn ended(&mut self, code: u32) {
        self.state = TerminalState::Ended(code);
    }

    pub fn connect(&self, window: Channel<InvokeResponseBody>) {
        self.output.connect(window);
    }

    pub fn drawn(&self, bytes: usize) {
        self.output.drawn(bytes);
    }

    /// What is typed after the program ended goes nowhere.
    pub fn type_text(&self, text: String) {
        let _ = self.input.send(text.into_bytes());
    }

    /// If it fails, the program only wraps its lines in the wrong place.
    pub fn resize(&self, size: TerminalSize) {
        let _ = self.pty.resize(size.into());
    }
}

impl Drop for Terminal {
    fn drop(&mut self) {
        self.output.close();
        match self.state {
            // It can have ended by itself just now.
            TerminalState::Running => drop(self.killer.kill()),
            TerminalState::Ended(_) => {}
        }
    }
}

/// `command` for a pseudo terminal, with what programs need to know about ours.
fn in_terminal(command: &Command) -> CommandBuilder {
    let mut builder = CommandBuilder::new(command.get_program());
    builder.args(command.get_args());
    builder.env("TERM", "xterm-256color");
    builder.env("COLORTERM", "truecolor");
    for (name, value) in command.get_envs() {
        match value {
            Some(value) => builder.env(name, value),
            None => builder.env_remove(name),
        }
    }
    builder
}

/// Linux reports the end of the program as an error.
fn print_all(mut reader: impl Read, output: &Output) {
    let mut buffer = [0u8; 16 * 1024];
    while let Ok(read @ 1..) = reader.read(&mut buffer) {
        output.print(&buffer[..read]);
    }
}

/// On a thread of its own, because a program that doesn't read blocks the one that writes.
fn type_all(mut writer: impl Write, typed: mpsc::Receiver<Vec<u8>>) {
    for bytes in typed {
        if writer
            .write_all(&bytes)
            .and_then(|()| writer.flush())
            .is_err()
        {
            break;
        }
    }
}

#[cfg(all(test, unix))]
mod tests {
    use std::time::{Duration, Instant};

    use super::*;

    const PATIENCE: Duration = Duration::from_secs(10);

    fn start(script: &str, job: TerminalJob) -> (Terminal, mpsc::Receiver<u32>) {
        let mut command = Command::new("sh");
        command.args(["-c", script]);
        start_command(&command, job)
    }

    fn start_command(command: &Command, job: TerminalJob) -> (Terminal, mpsc::Receiver<u32>) {
        let (sender, ended) = mpsc::channel();
        let terminal = Terminal::start(
            TerminalId::default(),
            job,
            command,
            TerminalSize::default(),
            move |code| {
                let _ = sender.send(code);
            },
        )
        .unwrap();
        (terminal, ended)
    }

    fn printed(terminal: &Terminal) -> mpsc::Receiver<Vec<u8>> {
        let (sender, received) = mpsc::channel();
        terminal.connect(Channel::new(move |body| {
            if let InvokeResponseBody::Raw(bytes) = body {
                let _ = sender.send(bytes);
            }
            Ok(())
        }));
        received
    }

    fn wait_for(received: &mpsc::Receiver<Vec<u8>>, wanted: &str) {
        let started = Instant::now();
        let mut text = String::new();
        while !text.contains(wanted) {
            let left = PATIENCE.saturating_sub(started.elapsed());
            let bytes = received
                .recv_timeout(left)
                .unwrap_or_else(|_| panic!("no {wanted:?} in {text:?}"));
            text.push_str(&String::from_utf8_lossy(&bytes));
        }
    }

    #[test]
    fn the_program_gets_what_is_typed_and_the_size() {
        let (terminal, ended) = start(
            "read name; echo \"hello $name\"; stty size; exit 3",
            TerminalJob::Run(Vec::new()),
        );
        let received = printed(&terminal);
        terminal.resize(TerminalSize::new(120, 40));
        terminal.type_text("world\n".into());
        wait_for(&received, "hello world");
        wait_for(&received, "40 120");
        assert_eq!(ended.recv_timeout(PATIENCE), Ok(3));
    }

    #[test]
    fn dropping_the_terminal_ends_its_program() {
        let (terminal, ended) = start("sleep 60", TerminalJob::Shell);
        drop(terminal);
        assert!(ended.recv_timeout(PATIENCE).is_ok());
    }

    #[test]
    fn a_shell_is_only_busy_while_it_runs_something() {
        let mut shell = Command::new("sh");
        shell.arg("-i").env("PS1", "ready>").env("ENV", "");
        let (terminal, _ended) = start_command(&shell, TerminalJob::Shell);
        let received = printed(&terminal);
        wait_for(&received, "ready>");
        assert!(!terminal.is_busy());
        terminal.type_text("echo st''arted; cat\n".into());
        wait_for(&received, "started");
        let started = Instant::now();
        while !terminal.is_busy() && started.elapsed() < PATIENCE {
            thread::sleep(Duration::from_millis(10));
        }
        assert!(terminal.is_busy());
    }

    #[test]
    fn a_run_is_busy_until_it_ended() {
        let (mut terminal, _ended) = start("cat", TerminalJob::Run(Vec::new()));
        assert!(terminal.is_busy());
        terminal.ended(0);
        assert!(!terminal.is_busy());
    }

    #[test]
    fn a_missing_program_is_refused() {
        let result = Terminal::start(
            TerminalId::default(),
            TerminalJob::Shell,
            &Command::new("devsetup-has-no-such-program"),
            TerminalSize::default(),
            drop,
        );
        let error = format!("{:#}", result.unwrap_err());
        assert!(error.starts_with("cannot start devsetup-has-no-such-program"));
    }
}
