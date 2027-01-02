use std::process::Command;
use std::sync::Arc;

use anyhow::{Context as _, Result, bail};

use crate::output::{Output, OutputTarget};
use crate::programs::{Programs, keep_windowless};
use crate::restart::session::Session;
use crate::system::{Environment, Platform};

const RUN_ONCE_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\RunOnce";
const RUN_ONCE_VALUE: &str = "devsetup";
pub const RESTART_DELAY_SECONDS: &str = "15";

/// What devsetup opens in after the restart.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResumeIn {
    /// Windows Terminal when it is installed, so the session gets its colours and font.
    Terminal,
    OwnWindow,
}

/// Registers this program to start again at the next sign-in, then restarts Windows after
/// `RESTART_DELAY_SECONDS`.
pub fn restart(env: &Environment, resume_in: ResumeIn) -> Result<()> {
    register(env, resume_in)?;
    schedule_restart()
}

/// Makes Windows start this program once after the next sign-in.
fn register(env: &Environment, resume_in: ResumeIn) -> Result<()> {
    let command = resume_command(env, resume_in)?;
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

/// The line RunOnce starts: this program with `--resume`.
fn resume_command(env: &Environment, resume_in: ResumeIn) -> Result<String> {
    let exe = std::env::current_exe().context("cannot find devsetup's own path")?;
    let line = format!(
        "{} {}",
        quoted(&exe.display().to_string()),
        Session::resume_flag()
    );
    let terminal = match resume_in {
        ResumeIn::Terminal => windows_terminal(env),
        ResumeIn::OwnWindow => None,
    };
    Ok(match terminal {
        Some(terminal) => format!("{} {line}", quoted(&terminal)),
        None => line,
    })
}

#[must_use]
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
    keep_windowless(command);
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

    #[test]
    fn a_window_of_its_own_needs_no_terminal() {
        let command = resume_command(&Environment::read(), ResumeIn::OwnWindow).unwrap();
        let exe = std::env::current_exe().unwrap().display().to_string();
        assert_eq!(command, format!("{} --resume", quoted(&exe)));
    }
}
