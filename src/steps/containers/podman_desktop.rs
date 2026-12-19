use anyhow::Result;

use crate::context::Context;
use crate::output::Status;

const WINGET_ID: &str = "RedHat.Podman-Desktop";

pub fn label(_ctx: &Context) -> String {
    "Podman Desktop".into()
}

/// Podman Desktop (Windows). It is a GUI app with no CLI on PATH, so winget's package
/// database is the detector; a manual install updates itself and is left alone.
pub fn run(ctx: &mut Context) -> Result<()> {
    ctx.phase("A) Checking whether Podman Desktop is installed");
    if !ctx.is_package_installed(WINGET_ID) {
        let manual = [
            ctx.env()
                .program_files()
                .map(|dir| dir.join("Podman Desktop")),
            ctx.env()
                .local_app_data()
                .map(|dir| dir.join("Programs").join("podman-desktop")),
        ]
        .into_iter()
        .flatten()
        .find(|dir| dir.exists());
        if let Some(dir) = manual {
            ctx.ok(&format!(
                "Podman Desktop found at {} (not winget-managed).",
                dir.display()
            ));
            ctx.info("Leaving it alone; it updates itself.");
            ctx.record("PodmanDesktop", Status::Skipped, "", "not winget-managed");
            return Ok(());
        }
        ctx.info("Podman Desktop is not installed.");
        ctx.phase("B) Installing Podman Desktop via winget");
        if ctx.dry_run() {
            ctx.act(&format!("would run: winget install --id {WINGET_ID}"));
            ctx.record("PodmanDesktop", Status::WouldInstall, "", "");
            return Ok(());
        }
        ctx.install_package(WINGET_ID)?;
        let version = ctx.installed_package_version(WINGET_ID).unwrap_or_default();
        ctx.ok(&format!("Podman Desktop installed ({version})."));
        ctx.record("PodmanDesktop", Status::Installed, &version, "");
        return Ok(());
    }

    let current = ctx
        .installed_package_version(WINGET_ID)
        .unwrap_or_else(|| "unknown".into());
    ctx.ok(&format!("Podman Desktop {current} installed."));
    if ctx.args().skips_updates() {
        ctx.skip("Update check suppressed by --skip-updates.");
        ctx.record("PodmanDesktop", Status::Skipped, &current, "");
        return Ok(());
    }
    ctx.phase("B) Checking for a newer Podman Desktop release");
    if !ctx.has_package_upgrade(WINGET_ID) {
        ctx.ok(&format!("Podman Desktop is up to date ({current})."));
        ctx.record("PodmanDesktop", Status::UpToDate, &current, "");
        return Ok(());
    }
    let latest = ctx
        .available_package_version(WINGET_ID)
        .unwrap_or_else(|| "newer version".into());
    ctx.info(&format!("Update available: {current} -> {latest}"));
    ctx.phase("C) Updating Podman Desktop");
    if ctx.dry_run() {
        ctx.act(&format!("would run: winget upgrade --id {WINGET_ID}"));
        ctx.record(
            "PodmanDesktop",
            Status::WouldUpdate,
            &current,
            &format!("-> {latest}"),
        );
        return Ok(());
    }
    ctx.upgrade_package(WINGET_ID)?;
    let new = ctx.installed_package_version(WINGET_ID).unwrap_or(latest);
    ctx.ok(&format!("Podman Desktop updated: {current} -> {new}"));
    ctx.record(
        "PodmanDesktop",
        Status::Updated,
        &new,
        &format!("was {current}"),
    );
    Ok(())
}
