use std::ffi::OsStr;
use std::io::IsTerminal;
use std::process::Command;
use std::sync::Arc;
use std::sync::mpsc::{self, Sender};
use std::thread;
use std::time::Duration;

use anyhow::{Context as _, Result, anyhow, bail};
use ratatui::DefaultTerminal;
use ratatui::crossterm::event::{self, Event as TerminalEvent, KeyEvent, KeyEventKind};

use crate::options::CliArgs;
use crate::output::{Event, Output, OutputTarget};
use crate::programs::Programs;
use crate::runner::{self, CancelToken, Outcome};
use crate::system::{Environment, Platform};
use crate::tui::data_structures::{App, AppEvent, Suspend, TuiArgs};
use crate::tui::views;

const TICK: Duration = Duration::from_millis(100);

/// Forces the command-line output even in a terminal without other options.
pub const PLAIN_FLAG: &str = "--plain";

const RUN_ONCE_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\RunOnce";
const RUN_ONCE_VALUE: &str = "devsetup";
const RESTART_DELAY_SECONDS: &str = "15";

/// The interactive screen is for a person at a terminal who gave no command-line options.
pub fn wanted(args: &[String]) -> bool {
    std::io::stdout().is_terminal()
        && std::io::stdin().is_terminal()
        && TuiArgs::parse(args).is_ok()
}

pub fn run(args: Vec<String>, env: Environment) -> Result<i32> {
    let args = TuiArgs::parse(&args)?;
    let mut app = App::new(args.resume, env);
    let terminal = ratatui::init();
    let result = event_loop(terminal, &mut app);
    ratatui::restore();
    result?;
    Ok(app.exit_code)
}

fn event_loop(mut terminal: DefaultTerminal, app: &mut App) -> Result<()> {
    while !app.quit {
        terminal.draw(|frame| views::draw(frame, app))?;
        if let Some(key) = next_key()? {
            app.handle_key(key);
        }
        app.drain_events();
        app.tick = app.tick.wrapping_add(1);
        if let Some(job) = app.pending.take() {
            terminal = suspended(app, job);
        }
    }
    Ok(())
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

/// Hands the real terminal to `job` and takes it back afterwards.
fn suspended(app: &mut App, job: Suspend) -> DefaultTerminal {
    ratatui::restore();
    match job {
        Suspend::Sudo => app.after_sudo(confirm_sudo()),
        Suspend::Terminal => run_plain(app),
        Suspend::Shell => open_shell(app),
        Suspend::Restart => restart(app),
    }
    ratatui::init()
}

// runs

/// `options` as devsetup's own command line would parse them.
fn cli_args(options: Vec<String>) -> Result<CliArgs> {
    CliArgs::parse(options)?.ok_or_else(|| anyhow!("unexpected --help"))
}

/// Lists the steps on a worker thread and, when `check` is set, dry-runs them all,
/// reporting both to the screen.
pub fn spawn_scan(
    generation: u64,
    options: Vec<String>,
    check: bool,
    env: Environment,
    tx: Sender<AppEvent>,
) {
    thread::spawn(move || {
        let listing = cli_args(options.clone())
            .and_then(|args| runner::listing(args, &env))
            .map_err(|err| format!("{err:#}"));
        let listed = listing.is_ok();
        let _ = tx.send(AppEvent::Listed {
            generation,
            result: listing,
        });
        if !listed || !check {
            return;
        }
        let scan_args = [options, vec!["--dry-run".into(), "--no-log".into()]].concat();
        let result = forward_events(
            &tx,
            |event| AppEvent::Scan { generation, event },
            |target| runner::execute(cli_args(scan_args)?, &env, target, &CancelToken::new()),
        );
        let _ = tx.send(AppEvent::Scanned { generation, result });
    });
}

/// Runs devsetup with `options` on a worker thread, reporting every line to the screen.
/// `cancel` stops it before its next step.
pub fn start_run(
    options: Vec<String>,
    cancel: CancelToken,
    env: Environment,
    tx: Sender<AppEvent>,
) {
    thread::spawn(move || {
        let result = forward_events(&tx, AppEvent::Run, |target| {
            runner::execute(cli_args(options)?, &env, target, &cancel)
        });
        let _ = tx.send(AppEvent::RunDone(result));
    });
}

/// Runs `work` with a channel for its output and passes every event on to the screen. Returns
/// after the last event was passed on, so the result never overtakes the output before it.
fn forward_events(
    tx: &Sender<AppEvent>,
    wrap: impl Fn(Event) -> AppEvent + Send,
    work: impl FnOnce(OutputTarget) -> Result<Outcome>,
) -> Result<Outcome, String> {
    let (events, received) = mpsc::channel();
    thread::scope(|scope| {
        // Ends once the run is over, because its output owns the only sender.
        scope.spawn(move || {
            for event in received {
                let _ = tx.send(wrap(event));
            }
        });
        work(OutputTarget::Channel(events)).map_err(|err| format!("{err:#}"))
    })
}

// suspended work

/// apt and chsh run through sudo; asking once up front keeps the password prompt out of
/// the live screen, which could not take the input.
fn confirm_sudo() -> bool {
    println!("devsetup needs sudo for system packages; confirm once for this run:");
    Command::new("sudo")
        .arg("-v")
        .status()
        .is_ok_and(|status| status.success())
}

/// The same plan with the plain console output, for steps that want to ask something.
fn run_plain(app: &mut App) {
    let args = app.plan_args();
    println!("$ devsetup {}", args.join(" "));
    if let Err(err) = runner::run(args, &app.env) {
        println!("error: {err:#}");
    }
    println!("\npress Enter to return to the devsetup screen");
    let _ = std::io::stdin().lines().next();
    app.mark_unchecked();
}

fn open_shell(app: &mut App) {
    let shell = app.env.shell().unwrap_or(OsStr::new("sh"));
    println!("starting a fresh shell; exit it to finish");
    let _ = Command::new(shell).status();
    app.quit = true;
}

/// Registers devsetup to start again at the next sign-in, then restarts Windows.
fn restart(app: &mut App) {
    match register_resume(&app.env).and_then(|()| schedule_restart()) {
        Ok(()) => {
            println!(
                "Windows restarts in {RESTART_DELAY_SECONDS} seconds; devsetup opens again after you sign in."
            );
            println!("To stop the restart: shutdown /a");
            app.quit = true;
        }
        Err(err) => {
            app.restart_prompt = false;
            app.message = Some(format!("could not schedule the restart: {err:#}"));
        }
    }
}

fn register_resume(env: &Environment) -> Result<()> {
    let command = resume_command(env)?;
    succeed(Command::new("reg").args([
        "add",
        RUN_ONCE_KEY,
        "/v",
        RUN_ONCE_VALUE,
        "/t",
        "REG_SZ",
        "/d",
        &command,
        "/f",
    ]))
}

/// The line RunOnce starts: devsetup with `--resume`, inside Windows Terminal when it is
/// installed so the session gets its colours and font.
fn resume_command(env: &Environment) -> Result<String> {
    let exe = std::env::current_exe().context("cannot find devsetup's own path")?;
    let line = format!(
        "{} {}",
        quoted(&exe.display().to_string()),
        TuiArgs::resume_flag()
    );
    Ok(windows_terminal(env).map_or(line.clone(), |terminal| {
        format!("{} {line}", quoted(&terminal))
    }))
}

fn quoted(word: &str) -> String {
    if word.contains(' ') {
        format!("\"{word}\"")
    } else {
        word.to_string()
    }
}

fn windows_terminal(env: &Environment) -> Option<String> {
    let mut programs = Programs::new(Arc::new(Output::new(OutputTarget::Console)), env.clone());
    if let Ok(platform) = Platform::detect(env) {
        programs.refresh_path(&platform);
    }
    programs.find("wt").map(|path| path.display().to_string())
}

fn schedule_restart() -> Result<()> {
    succeed(Command::new("shutdown").args([
        "/r",
        "/t",
        RESTART_DELAY_SECONDS,
        "/c",
        "devsetup restarts Windows to finish installing WSL.",
    ]))
}

fn succeed(command: &mut Command) -> Result<()> {
    let program = command.get_program().to_string_lossy().into_owned();
    let output = command
        .output()
        .with_context(|| format!("cannot start {program}"))?;
    if !output.status.success() {
        bail!(
            "{program} failed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::output::LineKind;

    #[test]
    fn the_result_follows_the_last_event() {
        let (tx, rx) = mpsc::channel();
        let result = forward_events(&tx, AppEvent::Run, |target| {
            let output = Output::new(target);
            for number in 0..100 {
                output.publish(Event::Line {
                    kind: LineKind::Info,
                    text: number.to_string(),
                });
            }
            Ok(Outcome::new(0, None))
        });
        let _ = tx.send(AppEvent::RunDone(result));
        drop(tx);

        let received: Vec<AppEvent> = rx.into_iter().collect();
        assert_eq!(received.len(), 101);
        assert!(matches!(received.last(), Some(AppEvent::RunDone(Ok(_)))));
    }
}
