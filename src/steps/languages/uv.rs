use anyhow::{Result, bail};

use crate::context::Context;
use crate::output::Status;
use crate::packages::PackageManager;
use crate::programs::Programs;
use crate::system::{self, Version};

const WINGET_ID: &str = "astral-sh.uv";

pub fn label(_ctx: &Context) -> String {
    "uv (Astral Python package manager)".into()
}

/// uv (Astral's Python package manager), installed with Astral's own installer and updated
/// through `uv self update`. A uv that winget or the distro owns is updated by its owner
/// instead, since two copies would fight over PATH order.
pub fn run(ctx: &mut Context) -> Result<()> {
    ctx.out.phase("A) Checking whether uv is installed");
    let Some(location) = ctx.programs.find("uv") else {
        ctx.out.info("uv was not found on PATH.");
        ctx.out
            .phase("B) Installing the latest uv via the official Astral installer");
        if ctx.dry_run() {
            ctx.out.act("would run the Astral installer (astral.sh/uv)");
            ctx.out.record("uv", Status::WouldInstall, "", "");
            return Ok(());
        }
        run_installer(ctx)?;
        ctx.programs.refresh_path(&ctx.platform);
        match uv_version(&ctx.programs) {
            Some(version) => {
                ctx.out.ok(&format!("uv {version} installed."));
                ctx.out
                    .record("uv", Status::Installed, version.as_str(), "");
            }
            None => {
                ctx.out
                    .warn("uv installed, but not yet visible on PATH. Open a new terminal.");
                ctx.out
                    .record("uv", Status::Installed, "", "restart terminal for PATH");
            }
        }
        return Ok(());
    };

    let installed = uv_version(&ctx.programs);
    let current = installed
        .as_ref()
        .map_or_else(|| "unknown".into(), Version::to_string);
    ctx.out
        .ok(&format!("uv {current} found at {}", location.display()));
    if ctx.args.skips_updates() {
        ctx.out.skip("Update check suppressed by --skip-updates.");
        ctx.out.record("uv", Status::Skipped, &current, "");
        return Ok(());
    }

    ctx.out.phase("B) Checking for a newer uv release");
    if ctx.packages.manager() == PackageManager::Winget
        && ctx.packages.is_installed(&ctx.programs, WINGET_ID)
    {
        ctx.out.info("Install method: winget.");
        return ctx.ensure_system_package("uv", WINGET_ID, "uv", &["--version"]);
    }
    if ctx.platform.is_linux() && system::system_owned(&location) {
        ctx.out.info("Install method: system package.");
        let package = "uv";
        return ctx.ensure_system_package("uv", package, "uv", &["--version"]);
    }

    ctx.out.info("Install method: standalone installer.");
    match ctx.github_latest_tag("astral-sh/uv") {
        Ok(latest)
            if installed
                .as_ref()
                .is_some_and(|version| version.is_tagged(&latest)) =>
        {
            ctx.out.ok(&format!("uv is up to date ({current})."));
            ctx.out.record("uv", Status::UpToDate, &current, "");
            return Ok(());
        }
        Ok(latest) => ctx
            .out
            .info(&format!("Update available: {current} -> {latest}")),
        Err(_) => ctx
            .out
            .warn("Could not reach the GitHub release API; letting uv check for itself."),
    }

    ctx.out.phase("C) Updating uv via its own updater");
    if ctx.dry_run() {
        ctx.out.act("would run: uv self update");
        ctx.out
            .record("uv", Status::WouldUpdate, &current, "uv self update");
        return Ok(());
    }
    let run = ctx
        .programs
        .run_logged(&ctx.out, "uv", &["self", "update"])?;
    if !run.success() {
        bail!("uv self update failed with exit code {}", run.code());
    }
    ctx.programs.refresh_path(&ctx.platform);
    let updated = uv_version(&ctx.programs).or_else(|| installed.clone());
    let new = updated.as_ref().map_or(current.as_str(), Version::as_str);
    if updated.is_some() && updated == installed {
        ctx.out.ok(&format!("uv is up to date ({new})."));
        ctx.out.record("uv", Status::UpToDate, new, "");
    } else {
        ctx.out.ok(&format!("uv updated: {current} -> {new}"));
        ctx.out
            .record("uv", Status::Updated, new, &format!("was {current}"));
    }
    Ok(())
}

fn uv_version(programs: &Programs) -> Option<Version> {
    programs.tool_version("uv", &["--version"])
}

fn run_installer(ctx: &Context) -> Result<()> {
    if ctx.platform.is_windows() {
        let run = ctx.programs.run_logged(
            &ctx.out,
            "powershell",
            &[
                "-NoProfile",
                "-ExecutionPolicy",
                "ByPass",
                "-Command",
                "irm https://astral.sh/uv/install.ps1 | iex",
            ],
        )?;
        if !run.success() {
            bail!(
                "the uv installer failed with exit code {} (fallback: winget install --id {WINGET_ID})",
                run.code()
            );
        }
        return Ok(());
    }
    let dir = system::scratch_dir("uv")?;
    let script = dir.path().join("install.sh");
    ctx.download("https://astral.sh/uv/install.sh", &script)?;
    // PATH is handled by the shell-config step, so the installer must not edit rc files.
    let run = ctx.programs.run_attached_with_env(
        "sh",
        &[&script.to_string_lossy()],
        &[("UV_NO_MODIFY_PATH", "1")],
    )?;
    if !run.success() {
        bail!("the uv installer failed with exit code {}", run.code());
    }
    Ok(())
}
