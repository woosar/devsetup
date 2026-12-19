use anyhow::{Result, bail};

use crate::context::Context;
use crate::output::Status;
use crate::packages::PackageManager;
use crate::system::{self, Version};

const WINGET_ID: &str = "astral-sh.uv";

pub fn label(_ctx: &Context) -> String {
    "uv (Astral Python package manager)".into()
}

/// uv (Astral's Python package manager), installed with Astral's own installer and updated
/// through `uv self update`. A uv that winget or the distro owns is updated by its owner
/// instead, since two copies would fight over PATH order.
pub fn run(ctx: &mut Context) -> Result<()> {
    ctx.phase("A) Checking whether uv is installed");
    let Some(location) = ctx.find("uv") else {
        ctx.info("uv was not found on PATH.");
        ctx.phase("B) Installing the latest uv via the official Astral installer");
        if ctx.dry_run() {
            ctx.act("would run the Astral installer (astral.sh/uv)");
            ctx.record("uv", Status::WouldInstall, "", "");
            return Ok(());
        }
        run_installer(ctx)?;
        ctx.refresh_path();
        match uv_version(ctx) {
            Some(version) => {
                ctx.ok(&format!("uv {version} installed."));
                ctx.record("uv", Status::Installed, version.as_str(), "");
            }
            None => {
                ctx.warn("uv installed, but not yet visible on PATH. Open a new terminal.");
                ctx.record("uv", Status::Installed, "", "restart terminal for PATH");
            }
        }
        return Ok(());
    };

    let installed = uv_version(ctx);
    let current = installed
        .as_ref()
        .map_or_else(|| "unknown".into(), Version::to_string);
    ctx.ok(&format!("uv {current} found at {}", location.display()));
    if ctx.args().skips_updates() {
        ctx.skip("Update check suppressed by --skip-updates.");
        ctx.record("uv", Status::Skipped, &current, "");
        return Ok(());
    }

    ctx.phase("B) Checking for a newer uv release");
    if ctx.package_manager() == PackageManager::Winget && ctx.is_package_installed(WINGET_ID) {
        ctx.info("Install method: winget.");
        return ctx.ensure_system_package("uv", WINGET_ID, "uv", &["--version"]);
    }
    if ctx.platform().is_linux() && system::system_owned(&location) {
        ctx.info("Install method: system package.");
        let package = "uv";
        return ctx.ensure_system_package("uv", package, "uv", &["--version"]);
    }

    ctx.info("Install method: standalone installer.");
    match ctx.github_latest_tag("astral-sh/uv") {
        Ok(latest)
            if installed
                .as_ref()
                .is_some_and(|version| version.is_tagged(&latest)) =>
        {
            ctx.ok(&format!("uv is up to date ({current})."));
            ctx.record("uv", Status::UpToDate, &current, "");
            return Ok(());
        }
        Ok(latest) => ctx.info(&format!("Update available: {current} -> {latest}")),
        Err(_) => ctx.warn("Could not reach the GitHub release API; letting uv check for itself."),
    }

    ctx.phase("C) Updating uv via its own updater");
    if ctx.dry_run() {
        ctx.act("would run: uv self update");
        ctx.record("uv", Status::WouldUpdate, &current, "uv self update");
        return Ok(());
    }
    let run = ctx.run_logged("uv", &["self", "update"])?;
    if !run.success() {
        bail!("uv self update failed with exit code {}", run.code());
    }
    ctx.refresh_path();
    let updated = uv_version(ctx).or_else(|| installed.clone());
    let new = updated.as_ref().map_or(current.as_str(), Version::as_str);
    if updated.is_some() && updated == installed {
        ctx.ok(&format!("uv is up to date ({new})."));
        ctx.record("uv", Status::UpToDate, new, "");
    } else {
        ctx.ok(&format!("uv updated: {current} -> {new}"));
        ctx.record("uv", Status::Updated, new, &format!("was {current}"));
    }
    Ok(())
}

fn uv_version(ctx: &Context) -> Option<Version> {
    ctx.tool_version("uv", &["--version"])
}

fn run_installer(ctx: &Context) -> Result<()> {
    if ctx.platform().is_windows() {
        let run = ctx.run_logged(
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
    let run = ctx.run_attached_with_env(
        "sh",
        &[&script.to_string_lossy()],
        &[("UV_NO_MODIFY_PATH", "1")],
    )?;
    if !run.success() {
        bail!("the uv installer failed with exit code {}", run.code());
    }
    Ok(())
}
