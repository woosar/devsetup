use std::path::PathBuf;

use anyhow::Result;

use crate::context::Context;
use crate::data_structures::Step;
use crate::output::Status;
use crate::system::Platform;

const WINGET_ID: &str = "RedHat.Podman-Desktop";

/// Podman Desktop (Windows). It is a GUI app with no CLI on PATH, so winget's package
/// database is the detector; a manual install updates itself and is left alone.
pub struct PodmanDesktopStep;

impl Step for PodmanDesktopStep {
    fn id(&self) -> &'static str {
        "podman-desktop"
    }

    fn label(&self, _ctx: &Context) -> String {
        "Podman Desktop".into()
    }

    fn supports(&self, platform: &Platform) -> bool {
        platform.is_windows()
    }

    fn run(&self, ctx: &mut Context) -> Result<()> {
        ctx.out
            .phase("A) Checking whether Podman Desktop is installed");
        if !ctx.packages.is_installed(&ctx.programs, WINGET_ID) {
            let manual = [
                std::env::var_os("ProgramFiles")
                    .map(|dir| PathBuf::from(dir).join("Podman Desktop")),
                std::env::var_os("LOCALAPPDATA")
                    .map(|dir| PathBuf::from(dir).join("Programs").join("podman-desktop")),
            ]
            .into_iter()
            .flatten()
            .find(|dir| dir.exists());
            if let Some(dir) = manual {
                ctx.out.ok(&format!(
                    "Podman Desktop found at {} (not winget-managed).",
                    dir.display()
                ));
                ctx.out.info("Leaving it alone; it updates itself.");
                ctx.out
                    .record("PodmanDesktop", Status::Skipped, "", "not winget-managed");
                return Ok(());
            }
            ctx.out.info("Podman Desktop is not installed.");
            ctx.out.phase("B) Installing Podman Desktop via winget");
            if ctx.dry_run() {
                ctx.out
                    .act(&format!("would run: winget install --id {WINGET_ID}"));
                ctx.out
                    .record("PodmanDesktop", Status::WouldInstall, "", "");
                return Ok(());
            }
            ctx.packages.install(&ctx.programs, WINGET_ID, &ctx.out)?;
            let version = ctx
                .packages
                .installed_version(&ctx.programs, WINGET_ID)
                .unwrap_or_default();
            ctx.out
                .ok(&format!("Podman Desktop installed ({version})."));
            ctx.out
                .record("PodmanDesktop", Status::Installed, &version, "");
            return Ok(());
        }

        let current = ctx
            .packages
            .installed_version(&ctx.programs, WINGET_ID)
            .unwrap_or_else(|| "unknown".into());
        ctx.out.ok(&format!("Podman Desktop {current} installed."));
        if ctx.args.skip_updates {
            ctx.out.skip("Update check suppressed by --skip-updates.");
            ctx.out
                .record("PodmanDesktop", Status::Skipped, &current, "");
            return Ok(());
        }
        ctx.out
            .phase("B) Checking for a newer Podman Desktop release");
        if !ctx
            .packages
            .upgrade_available(&ctx.programs, WINGET_ID, &ctx.out)
        {
            ctx.out
                .ok(&format!("Podman Desktop is up to date ({current})."));
            ctx.out
                .record("PodmanDesktop", Status::UpToDate, &current, "");
            return Ok(());
        }
        let latest = ctx
            .packages
            .available_version(&ctx.programs, WINGET_ID)
            .unwrap_or_else(|| "newer version".into());
        ctx.out
            .info(&format!("Update available: {current} -> {latest}"));
        ctx.out.phase("C) Updating Podman Desktop");
        if ctx.dry_run() {
            ctx.out
                .act(&format!("would run: winget upgrade --id {WINGET_ID}"));
            ctx.out.record(
                "PodmanDesktop",
                Status::WouldUpdate,
                &current,
                &format!("-> {latest}"),
            );
            return Ok(());
        }
        ctx.packages.upgrade(&ctx.programs, WINGET_ID, &ctx.out)?;
        let new = ctx
            .packages
            .installed_version(&ctx.programs, WINGET_ID)
            .unwrap_or(latest);
        ctx.out
            .ok(&format!("Podman Desktop updated: {current} -> {new}"));
        ctx.out.record(
            "PodmanDesktop",
            Status::Updated,
            &new,
            &format!("was {current}"),
        );
        Ok(())
    }
}
