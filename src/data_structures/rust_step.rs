use std::fs;

use anyhow::{Result, bail};

use crate::context::Context;
use crate::data_structures::Step;
use crate::output::Status;
use crate::packages::PackageManager;
use crate::programs::Programs;
use crate::system::{self, Platform};

const WINGET_ID: &str = "Rustlang.Rustup";

/// rustup and the default toolchain: stable, or beta with `--prerelease rust`. `rustup check`
/// decides whether anything is outdated; rustup itself is updated by whoever owns it (winget
/// and distro builds disable `rustup self update`).
pub struct RustStep;

impl Step for RustStep {
    fn id(&self) -> &'static str {
        "rust"
    }

    fn label(&self, ctx: &Context) -> String {
        format!("Rust (rustup, {} toolchain)", toolchain(ctx))
    }

    fn supports(&self, _platform: &Platform) -> bool {
        true
    }

    fn offers_prerelease(&self, _platform: &Platform) -> bool {
        true
    }

    fn run(&self, ctx: &mut Context) -> Result<()> {
        let toolchain = toolchain(ctx);
        // rustc links through the system C toolchain (cc, ld).
        ctx.ensure_prerequisites("Rust (linker)", &["build-essential"], &["base-devel"])?;
        ctx.out
            .phase("A) Checking whether the Rust toolchain is installed");
        let Some(rustup) = ctx.programs.find("rustup") else {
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
            let version = rustc_version(&ctx.programs).unwrap_or_default();
            ctx.out.ok(&format!("Rust {version} installed."));
            ctx.out.record("Rust", Status::Installed, &version, "");
            return Ok(());
        };

        let rustup_version = ctx
            .programs
            .tool_version("rustup", &["--version"])
            .unwrap_or_else(|| "unknown".into());
        let rustc = rustc_version(&ctx.programs);
        ctx.out.ok(&format!(
            "rustup {rustup_version} found at {}",
            rustup.display()
        ));
        match &rustc {
            Some(version) => ctx.out.ok(&format!("rustc {version} active")),
            None => ctx.out.warn(&format!(
                "No active rustc toolchain. Will install {toolchain}."
            )),
        }
        // Only stable and beta are ours to switch between; a nightly default is a deliberate choice.
        let default = default_toolchain(&ctx.programs).unwrap_or_default();
        let switch = rustc.is_some()
            && !default.starts_with(toolchain)
            && (default.starts_with("stable") || default.starts_with("beta"));
        if switch {
            ctx.out.info(&format!(
                "Default toolchain is {default}; switching to {toolchain}."
            ));
        }
        let rustc_text = rustc.clone().unwrap_or_default();
        if ctx.args.skip_updates {
            ctx.out.skip("Update check suppressed by --skip-updates.");
            ctx.out.record("Rust", Status::Skipped, &rustc_text, "");
            return Ok(());
        }

        // `rustup check` exits 100 when updates exist; that is a status, not a failure.
        ctx.out
            .phase("B) Checking for toolchain updates (rustup check)");
        let check = ctx
            .programs
            .capture("rustup", &["check"])
            .map(|run| system::clean_lines(&run.combined()))
            .unwrap_or_default();
        for line in &check {
            ctx.out.info(line);
        }
        let has_update = |line: &str| line.to_lowercase().contains("update available");
        let is_rustup_line = |line: &str| line.trim_start().starts_with("rustup ");
        let toolchain_outdated = check.is_empty()
            || check
                .iter()
                .any(|line| has_update(line) && !is_rustup_line(line));
        let rustup_outdated = check
            .iter()
            .any(|line| has_update(line) && is_rustup_line(line));
        let needs_toolchain = rustc.is_none() || switch;

        if !toolchain_outdated && !rustup_outdated && !needs_toolchain {
            ctx.out.ok(&format!(
                "Rust is up to date (rustc {rustc_text}, rustup {rustup_version})."
            ));
            ctx.out.record("Rust", Status::UpToDate, &rustc_text, "");
            return Ok(());
        }

        ctx.out.phase("C) Updating Rust");
        if ctx.dry_run() {
            if needs_toolchain {
                ctx.out.act(&format!(
                    "would run: rustup toolchain install {toolchain} && rustup default {toolchain}"
                ));
            }
            if toolchain_outdated {
                ctx.out.act("would run: rustup update");
            }
            if rustup_outdated {
                ctx.out.act("would update rustup itself");
            }
            ctx.out.record("Rust", Status::WouldUpdate, &rustc_text, "");
            return Ok(());
        }

        let mut problems = Vec::new();
        let mut blocked = String::new();
        if needs_toolchain {
            let run = ctx.programs.run_logged(
                &ctx.out,
                "rustup",
                &["toolchain", "install", toolchain],
            )?;
            if run.success() {
                ctx.programs.capture("rustup", &["default", toolchain]);
            } else {
                problems.push(format!(
                    "rustup toolchain install {toolchain} exit {}",
                    run.code
                ));
            }
        }
        if toolchain_outdated {
            let run = ctx.programs.run_logged(&ctx.out, "rustup", &["update"])?;
            if !run.success() {
                problems.push(format!("rustup update exit {}", run.code));
            }
        }
        if rustup_outdated {
            if ctx.package_manager == Some(PackageManager::Winget)
                && PackageManager::Winget.is_installed(&ctx.programs, WINGET_ID)
            {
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
                    blocked = format!("rustup update blocked: in use by {busy}");
                } else if let Err(err) =
                    PackageManager::Winget.upgrade(&ctx.programs, WINGET_ID, &ctx.out)
                {
                    problems.push(format!("{err:#}"));
                }
            } else if ctx.platform.is_linux() && system::system_owned(&rustup) {
                ctx.out
                    .info("rustup itself is a system package; the system upgrade updates it.");
            } else {
                let run = ctx
                    .programs
                    .run_logged(&ctx.out, "rustup", &["self", "update"])?;
                if !run.success() {
                    problems.push(format!("rustup self update exit {}", run.code));
                }
            }
        }

        ctx.programs.refresh_path(&ctx.platform);
        let new = rustc_version(&ctx.programs).unwrap_or_default();
        if !problems.is_empty() {
            ctx.out.fail(&problems.join("; "));
            ctx.out
                .record("Rust", Status::Failed, &new, &problems.join("; "));
        } else if new != rustc_text {
            ctx.out.ok(&format!("Rust updated: {rustc_text} -> {new}"));
            ctx.out
                .record("Rust", Status::Updated, &new, &format!("was {rustc_text}"));
        } else {
            ctx.out.ok(&format!("Rust is up to date ({new})."));
            ctx.out.record("Rust", Status::UpToDate, &new, &blocked);
        }
        Ok(())
    }
}

/// `beta` is Rust's release-candidate train; it becomes the next stable six weeks later.
fn toolchain(ctx: &Context) -> &'static str {
    if ctx.args.prerelease("rust") {
        "beta"
    } else {
        "stable"
    }
}

/// The default toolchain's name, e.g. `stable-x86_64-pc-windows-msvc`.
fn default_toolchain(programs: &Programs) -> Option<String> {
    let run = programs
        .capture("rustup", &["default"])
        .filter(|run| run.success())?;
    run.stdout.split_whitespace().next().map(str::to_string)
}

fn rustc_version(programs: &Programs) -> Option<String> {
    programs.tool_version("rustc", &["--version"])
}

fn install_rustup(ctx: &Context) -> Result<()> {
    if ctx.platform.is_windows() {
        return PackageManager::Winget.install(&ctx.programs, WINGET_ID, &ctx.out);
    }
    let dir = system::temp_dir("rustup")?;
    let script = dir.join("rustup-init.sh");
    ctx.download("https://sh.rustup.rs", &script)?;
    // PATH comes from the shell-config step (it sources ~/.cargo/env).
    let run = ctx
        .programs
        .run_attached("sh", &[&script.to_string_lossy(), "-y", "--no-modify-path"]);
    let _ = fs::remove_dir_all(&dir);
    let run = run?;
    if !run.success() {
        bail!("rustup-init failed with exit code {}", run.code);
    }
    Ok(())
}
