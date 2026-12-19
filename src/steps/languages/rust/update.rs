use std::path::Path;

use anyhow::Result;

use crate::context::Context;
use crate::packages::PackageManager;
use crate::steps::languages::rust::pending_update::PendingUpdate;
use crate::system;

pub const WINGET_ID: &str = "Rustlang.Rustup";

/// How one update went. The others still run when one of them doesn't work out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpdateOutcome {
    Done,
    Failed(String),
    /// Something is running that the installer would have to replace.
    Blocked(String),
}

pub fn preview(ctx: &Context, pending: &[PendingUpdate], toolchain: &str) {
    for update in pending {
        match update {
            PendingUpdate::SwitchToolchain => ctx.out.act(&format!(
                "would run: rustup toolchain install {toolchain} && rustup default {toolchain}"
            )),
            PendingUpdate::UpdateToolchains => ctx.out.act("would run: rustup update"),
            PendingUpdate::UpdateRustup => ctx.out.act("would update rustup itself"),
        }
    }
}

pub fn apply(
    ctx: &mut Context,
    update: PendingUpdate,
    toolchain: &str,
    rustup: &Path,
) -> Result<UpdateOutcome> {
    match update {
        PendingUpdate::SwitchToolchain => switch_toolchain(ctx, toolchain),
        PendingUpdate::UpdateToolchains => run_rustup(ctx, &["update"]),
        PendingUpdate::UpdateRustup => update_rustup(ctx, rustup),
    }
}

fn switch_toolchain(ctx: &Context, toolchain: &str) -> Result<UpdateOutcome> {
    let outcome = run_rustup(ctx, &["toolchain", "install", toolchain])?;
    if outcome == UpdateOutcome::Done {
        ctx.programs.capture("rustup", &["default", toolchain]);
    }
    Ok(outcome)
}

/// Updates rustup itself through whoever owns it.
fn update_rustup(ctx: &mut Context, rustup: &Path) -> Result<UpdateOutcome> {
    if ctx.packages.manager() == PackageManager::Winget
        && ctx.packages.is_installed(&ctx.programs, WINGET_ID)
    {
        return Ok(update_through_winget(ctx, rustup));
    }
    if ctx.platform.is_linux() && system::system_owned(rustup) {
        ctx.out
            .info("rustup itself is a system package; the system upgrade updates it.");
        return Ok(UpdateOutcome::Done);
    }
    run_rustup(ctx, &["self", "update"])
}

fn update_through_winget(ctx: &mut Context, rustup: &Path) -> UpdateOutcome {
    ctx.out
        .info("rustup itself is winget-managed; upgrading through winget.");
    // rustup-init replaces the cargo/rustc/rustup proxies in ~/.cargo/bin, which an
    // IDE's rust-analyzer or a `cargo run` of devsetup itself keeps running.
    let busy = rustup
        .parent()
        .map(|dir| ctx.programs.busy_programs(dir))
        .unwrap_or_default();
    if !busy.is_empty() {
        ctx.out.warn(&format!(
            "rustup update blocked: {busy} running from ~/.cargo/bin."
        ));
        ctx.out.info("Close the IDE / cargo processes (and run devsetup from its built exe, not `cargo run`), then re-run.");
        return UpdateOutcome::Blocked(format!("rustup update blocked: in use by {busy}"));
    }
    match ctx.packages.upgrade(&ctx.programs, WINGET_ID, &ctx.out) {
        Ok(()) => UpdateOutcome::Done,
        Err(err) => UpdateOutcome::Failed(format!("{err:#}")),
    }
}

fn run_rustup(ctx: &Context, args: &[&str]) -> Result<UpdateOutcome> {
    let run = ctx.programs.run_logged(&ctx.out, "rustup", args)?;
    Ok(if run.success() {
        UpdateOutcome::Done
    } else {
        UpdateOutcome::Failed(format!("rustup {} exit {}", args.join(" "), run.code()))
    })
}
