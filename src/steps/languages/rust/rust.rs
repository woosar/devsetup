use anyhow::{Result, bail};

use crate::context::Context;
use crate::options::Track;
use crate::output::Status;
use crate::programs::Programs;
use crate::step::Step;
use crate::steps::languages::rust::pending_update::{ActiveToolchain, PendingUpdate};
use crate::steps::languages::rust::update::{UpdateOutcome, WINGET_ID, apply, preview};
use crate::system::{self, Version};

pub fn label(ctx: &Context) -> String {
    format!("Rust (rustup, {} toolchain)", toolchain(ctx))
}

/// rustup and the default toolchain: stable, or beta with `--prerelease rust`. `rustup check`
/// decides whether anything is outdated; rustup itself is updated by whoever owns it (winget
/// and distro builds disable `rustup self update`).
pub fn run(ctx: &mut Context) -> Result<()> {
    let toolchain = toolchain(ctx);
    // rustc links through the system C toolchain (cc, ld).
    ctx.ensure_prerequisites("Rust (linker)", &["build-essential"], &["base-devel"])?;
    ctx.out
        .phase("A) Checking whether the Rust toolchain is installed");
    let Some(rustup) = ctx.programs.find("rustup") else {
        return install(ctx, toolchain);
    };
    let rustup_version = ctx
        .programs
        .tool_version("rustup", &["--version"])
        .map_or_else(|| "unknown".into(), |version| version.to_string());
    ctx.out.ok(&format!(
        "rustup {rustup_version} found at {}",
        rustup.display()
    ));
    let rustc = rustc_version(&ctx.programs);
    let active = active_toolchain(ctx, rustc.as_ref(), toolchain);
    let before = rustc.as_ref().map_or("", Version::as_str);
    if ctx.args.skips_updates() {
        ctx.out.skip("Update check suppressed by --skip-updates.");
        ctx.out.record("Rust", Status::Skipped, before, "");
        return Ok(());
    }

    ctx.out
        .phase("B) Checking for toolchain updates (rustup check)");
    let pending = PendingUpdate::all(active, &rustup_check(ctx));
    if pending.is_empty() {
        ctx.out.ok(&format!(
            "Rust is up to date (rustc {before}, rustup {rustup_version})."
        ));
        ctx.out.record("Rust", Status::UpToDate, before, "");
        return Ok(());
    }

    ctx.out.phase("C) Updating Rust");
    if ctx.dry_run() {
        preview(ctx, &pending, toolchain);
        ctx.out.record("Rust", Status::WouldUpdate, before, "");
        return Ok(());
    }
    let outcomes = pending
        .into_iter()
        .map(|update| apply(ctx, update, toolchain, &rustup))
        .collect::<Result<Vec<_>>>()?;
    report(ctx, before, &outcomes);
    Ok(())
}

fn install(ctx: &mut Context, toolchain: &str) -> Result<()> {
    ctx.out.info("rustup was not found on PATH.");
    ctx.out
        .phase(&format!("B) Installing rustup + the {toolchain} toolchain"));
    if ctx.dry_run() {
        ctx.out.act(&format!(
            "would install rustup and the {toolchain} toolchain"
        ));
        ctx.out.record("Rust", Status::WouldInstall, "", "");
        return Ok(());
    }
    install_rustup(ctx)?;
    ctx.programs.refresh_path(&ctx.platform);
    if ctx.programs.find("rustup").is_none() {
        ctx.out
            .warn("rustup installed, but not yet visible on PATH. Open a new terminal.");
        ctx.out
            .record("Rust", Status::Installed, "", "restart terminal for PATH");
        return Ok(());
    }
    ctx.programs
        .run_logged(&ctx.out, "rustup", &["toolchain", "install", toolchain])?;
    ctx.programs.capture("rustup", &["default", toolchain]);
    let version = rustc_version(&ctx.programs);
    let version = version.as_ref().map_or("", Version::as_str);
    ctx.out.ok(&format!("Rust {version} installed."));
    ctx.out.record("Rust", Status::Installed, version, "");
    Ok(())
}

/// Says which toolchain is active, and what is going to happen to it.
fn active_toolchain(ctx: &Context, rustc: Option<&Version>, wanted: &str) -> ActiveToolchain {
    match rustc {
        Some(version) => ctx.out.ok(&format!("rustc {version} active")),
        None => ctx.out.warn(&format!(
            "No active rustc toolchain. Will install {wanted}."
        )),
    }
    let default = default_toolchain(&ctx.programs).unwrap_or_default();
    let active = ActiveToolchain::new(rustc, &default, wanted);
    if active == ActiveToolchain::OtherTrain {
        ctx.out.info(&format!(
            "Default toolchain is {default}; switching to {wanted}."
        ));
    }
    active
}

/// The lines of `rustup check`. It exits 100 when updates exist; that is a status, not a
/// failure.
fn rustup_check(ctx: &Context) -> Vec<String> {
    let lines = ctx
        .programs
        .capture("rustup", &["check"])
        .map(|run| system::clean_lines(&run.combined()))
        .unwrap_or_default();
    for line in &lines {
        ctx.out.info(line);
    }
    lines
}

fn report(ctx: &mut Context, before: &str, outcomes: &[UpdateOutcome]) {
    ctx.programs.refresh_path(&ctx.platform);
    let new = rustc_version(&ctx.programs);
    let new = new.as_ref().map_or("", Version::as_str);
    let problems: Vec<&str> = outcomes
        .iter()
        .filter_map(|outcome| match outcome {
            UpdateOutcome::Failed(problem) => Some(problem.as_str()),
            UpdateOutcome::Done | UpdateOutcome::Blocked(_) => None,
        })
        .collect();
    if !problems.is_empty() {
        let problems = problems.join("; ");
        ctx.out.fail(&problems);
        ctx.out.record("Rust", Status::Failed, new, &problems);
    } else if new != before {
        ctx.out.ok(&format!("Rust updated: {before} -> {new}"));
        ctx.out
            .record("Rust", Status::Updated, new, &format!("was {before}"));
    } else {
        let blocked = outcomes.iter().find_map(|outcome| match outcome {
            UpdateOutcome::Blocked(reason) => Some(reason.as_str()),
            UpdateOutcome::Done | UpdateOutcome::Failed(_) => None,
        });
        ctx.out.ok(&format!("Rust is up to date ({new})."));
        ctx.out
            .record("Rust", Status::UpToDate, new, blocked.unwrap_or_default());
    }
}

/// `beta` is Rust's release-candidate train; it becomes the next stable six weeks later.
fn toolchain(ctx: &Context) -> &'static str {
    match ctx.args.track(Step::Rust) {
        Track::Prerelease => "beta",
        Track::Stable => "stable",
    }
}

/// The default toolchain's name, e.g. `stable-x86_64-pc-windows-msvc`.
fn default_toolchain(programs: &Programs) -> Option<String> {
    let run = programs
        .capture("rustup", &["default"])
        .filter(|run| run.success())?;
    run.stdout().split_whitespace().next().map(str::to_string)
}

fn rustc_version(programs: &Programs) -> Option<Version> {
    programs.tool_version("rustc", &["--version"])
}

fn install_rustup(ctx: &mut Context) -> Result<()> {
    if ctx.platform.is_windows() {
        return ctx.packages.install(&ctx.programs, WINGET_ID, &ctx.out);
    }
    let dir = system::scratch_dir("rustup")?;
    let script = dir.path().join("rustup-init.sh");
    ctx.download("https://sh.rustup.rs", &script)?;
    // PATH comes from the shell-config step (it sources ~/.cargo/env).
    let run = ctx
        .programs
        .run_attached("sh", &[&script.to_string_lossy(), "-y", "--no-modify-path"])?;
    if !run.success() {
        bail!("rustup-init failed with exit code {}", run.code());
    }
    Ok(())
}
