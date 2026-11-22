use std::fs;

use anyhow::{Result, bail};

use crate::data_structures::{Context, PackageManager, Platform, Status, Step};
use crate::helpers;

const WINGET_ID: &str = "astral-sh.uv";

/// uv (Astral's Python package manager), installed with Astral's own installer and updated
/// through `uv self update`. A uv that winget or the distro owns is updated by its owner
/// instead, since two copies would fight over PATH order.
pub struct UvStep;

impl Step for UvStep {
    fn id(&self) -> &'static str {
        "uv"
    }

    fn label(&self, _ctx: &Context) -> String {
        "uv (Astral Python package manager)".into()
    }

    fn supports(&self, _platform: &Platform) -> bool {
        true
    }

    fn run(&self, ctx: &mut Context) -> Result<()> {
        ctx.out.phase("A) Checking whether uv is installed");
        let Some(location) = helpers::find_program("uv") else {
            ctx.out.info("uv was not found on PATH.");
            ctx.out
                .phase("B) Installing the latest uv via the official Astral installer");
            if ctx.dry_run() {
                ctx.out.act("would run the Astral installer (astral.sh/uv)");
                ctx.out.record("uv", Status::WouldInstall, "", "");
                return Ok(());
            }
            run_installer(ctx)?;
            helpers::refresh_path(&ctx.platform);
            match uv_version() {
                Some(version) => {
                    ctx.out.ok(&format!("uv {version} installed."));
                    ctx.out.record("uv", Status::Installed, &version, "");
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

        let current = uv_version().unwrap_or_else(|| "unknown".into());
        ctx.out
            .ok(&format!("uv {current} found at {}", location.display()));
        if ctx.args.skip_updates {
            ctx.out.skip("Update check suppressed by --skip-updates.");
            ctx.out.record("uv", Status::Skipped, &current, "");
            return Ok(());
        }

        ctx.out.phase("B) Checking for a newer uv release");
        if ctx.package_manager == Some(PackageManager::Winget)
            && PackageManager::Winget.is_installed(WINGET_ID)
        {
            ctx.out.info("Install method: winget.");
            return helpers::ensure_system_package(ctx, "uv", WINGET_ID, "uv", &["--version"]);
        }
        if ctx.platform.is_linux() && helpers::system_owned(&location) {
            ctx.out.info("Install method: system package.");
            let package = "uv";
            return helpers::ensure_system_package(ctx, "uv", package, "uv", &["--version"]);
        }

        ctx.out.info("Install method: standalone installer.");
        match ctx.github_latest_tag("astral-sh/uv") {
            Ok(latest) if helpers::same_version(&current, &latest) => {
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
        let run = helpers::run_logged(&ctx.out, "uv", &["self", "update"])?;
        if !run.success() {
            bail!("uv self update failed with exit code {}", run.code);
        }
        helpers::refresh_path(&ctx.platform);
        let new = uv_version().unwrap_or_else(|| current.clone());
        if helpers::same_version(&new, &current) {
            ctx.out.ok(&format!("uv is up to date ({new})."));
            ctx.out.record("uv", Status::UpToDate, &new, "");
        } else {
            ctx.out.ok(&format!("uv updated: {current} -> {new}"));
            ctx.out
                .record("uv", Status::Updated, &new, &format!("was {current}"));
        }
        Ok(())
    }
}

fn uv_version() -> Option<String> {
    helpers::tool_version("uv", &["--version"])
}

fn run_installer(ctx: &Context) -> Result<()> {
    if ctx.platform.is_windows() {
        let run = helpers::run_logged(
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
                run.code
            );
        }
        return Ok(());
    }
    let dir = helpers::temp_dir("uv")?;
    let script = dir.join("install.sh");
    ctx.download("https://astral.sh/uv/install.sh", &script)?;
    // PATH is handled by the shell-config step, so the installer must not edit rc files.
    let run = helpers::run_attached_with_env(
        "sh",
        &[&script.to_string_lossy()],
        &[("UV_NO_MODIFY_PATH", "1")],
    );
    let _ = fs::remove_dir_all(&dir);
    let run = run?;
    if !run.success() {
        bail!("the uv installer failed with exit code {}", run.code);
    }
    Ok(())
}
