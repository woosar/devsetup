//! Work that needs the real terminal, so the screen steps aside for it.

use std::ffi::OsStr;
use std::process::Command;

use anyhow::Result;

use crate::runner;
use crate::system::Environment;
use crate::tui::terminal::resume;

/// apt and chsh run through sudo; asking once up front keeps the password prompt out of
/// the live screen, which could not take the input.
pub fn confirm_sudo() -> bool {
    println!("devsetup needs sudo for system packages; confirm once for this run:");
    Command::new("sudo")
        .arg("-v")
        .status()
        .is_ok_and(|status| status.success())
}

/// The same plan with the plain console output, for steps that want to ask something.
pub fn run_plain(args: Vec<String>, env: &Environment) {
    println!("$ devsetup {}", args.join(" "));
    if let Err(err) = runner::run(args, env) {
        println!("error: {err:#}");
    }
    println!("\npress Enter to return to the devsetup screen");
    let _ = std::io::stdin().lines().next();
}

pub fn open_shell(env: &Environment) {
    println!("starting a fresh shell; exit it to finish");
    let _ = Command::new(env.shell().unwrap_or(OsStr::new("sh"))).status();
}

/// Registers devsetup to start again at the next sign-in, then restarts Windows.
pub fn restart(env: &Environment) -> Result<()> {
    resume::register(env)?;
    resume::schedule_restart()?;
    println!(
        "Windows restarts in {} seconds; devsetup opens again after you sign in.",
        resume::RESTART_DELAY_SECONDS
    );
    println!("To stop the restart: shutdown /a");
    Ok(())
}
