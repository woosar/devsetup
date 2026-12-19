//! Restarting Windows in the middle of the setup, and coming back after the sign-in.

use std::process::Command;
use std::sync::Arc;

use anyhow::{Context as _, Result, bail};

use crate::output::{Output, OutputTarget};
use crate::programs::Programs;
use crate::system::{Environment, Platform};
use crate::tui::data_structures::TuiArgs;

const RUN_ONCE_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\RunOnce";
const RUN_ONCE_VALUE: &str = "devsetup";
pub const RESTART_DELAY_SECONDS: &str = "15";

/// Makes Windows start devsetup once after the next sign-in.
pub fn register(env: &Environment) -> Result<()> {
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

pub fn schedule_restart() -> Result<()> {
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
