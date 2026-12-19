use anyhow::Result;

use crate::context::Context;
use crate::options::Track;
use crate::output::Status;
use crate::step::Step;
use crate::system::Version;

const WINGET_ID: &str = "Microsoft.WSL";

pub fn label(_ctx: &Context) -> String {
    "WSL (Windows Subsystem for Linux)".into()
}

/// WSL itself (winget's store package, or `wsl --update` for the inbox one). With
/// `--prerelease wsl` it follows WSL's GitHub pre-releases through `wsl --update --pre-release`.
/// Nothing is started: no distro is installed, the Linux setup is the Linux build's job.
pub fn run(ctx: &mut Context) -> Result<()> {
    ctx.phase("A) Checking whether WSL is installed");
    // wsl.exe ships with Windows even without the feature; `wsl --version` succeeding is the real test.
    match wsl_version(ctx) {
        None => {
            if install(ctx)? == Installation::Incomplete {
                return Ok(());
            }
        }
        Some(version) => {
            ctx.ok(&format!("WSL {version} present."));
            if ctx.args().skips_updates() {
                ctx.skip("Update check suppressed by --skip-updates.");
                ctx.record("WSL", Status::Skipped, version.as_str(), "");
            } else if ctx.args().track(Step::Wsl) == Track::Prerelease {
                ctx.phase("B) Checking for a newer WSL pre-release");
                update_prerelease(ctx, &version)?;
            } else {
                ctx.phase("B) Checking for a newer WSL release");
                update(ctx, &version)?;
            }
        }
    }

    ctx.info("No distro is installed or started. For the Linux setup, run the Linux build of devsetup inside one.");
    Ok(())
}

/// Whether WSL can be used after installing it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Installation {
    Complete,
    /// A dry run, or Windows has to restart first.
    Incomplete,
}

fn install(ctx: &mut Context) -> Result<Installation> {
    ctx.info("WSL is not installed (wsl.exe is only the inbox stub).");
    ctx.phase("B) Installing WSL via winget");
    if ctx.dry_run() {
        ctx.act(&format!("would run: winget install --id {WINGET_ID}"));
        ctx.record("WSL", Status::WouldInstall, "", "");
        return Ok(Installation::Incomplete);
    }
    if !ctx.is_elevated() {
        ctx.warn("Installing WSL requires elevation; Windows will prompt.");
    }
    ctx.install_package(WINGET_ID)?;
    let Some(version) = wsl_version(ctx) else {
        ctx.warn("WSL installed but not active yet. A REBOOT is required before it works.");
        ctx.record("WSL", Status::Installed, "", "reboot required");
        return Ok(Installation::Incomplete);
    };
    ctx.ok(&format!("WSL {version} installed."));
    ctx.record("WSL", Status::Installed, version.as_str(), "");
    Ok(Installation::Complete)
}

/// Updates WSL through whoever owns it: winget, or WSL's built-in updater.
fn update(ctx: &mut Context, version: &Version) -> Result<()> {
    if !ctx.is_package_installed(WINGET_ID) {
        ctx.info("Not winget-managed; using the built-in updater.");
        return update_itself(ctx, version);
    }
    if !ctx.has_package_upgrade(WINGET_ID) {
        ctx.ok(&format!("WSL is up to date ({version})."));
        ctx.record("WSL", Status::UpToDate, version.as_str(), "");
        return Ok(());
    }
    let latest = ctx
        .available_package_version(WINGET_ID)
        .unwrap_or_else(|| "newer version".into());
    ctx.info(&format!("Update available: {version} -> {latest}"));
    ctx.phase("C) Updating WSL");
    if ctx.dry_run() {
        ctx.act(&format!("would run: winget upgrade --id {WINGET_ID}"));
        let detail = format!("-> {latest}");
        ctx.record("WSL", Status::WouldUpdate, version.as_str(), &detail);
        return Ok(());
    }
    ctx.upgrade_package(WINGET_ID)?;
    let new = wsl_version(ctx).map_or(latest, |version| version.to_string());
    ctx.ok(&format!("WSL updated: {version} -> {new}"));
    ctx.record("WSL", Status::Updated, &new, &format!("was {version}"));
    Ok(())
}

fn update_itself(ctx: &mut Context, version: &Version) -> Result<()> {
    if ctx.dry_run() {
        ctx.act("would run: wsl --update");
        ctx.record("WSL", Status::WouldUpdate, version.as_str(), "");
        return Ok(());
    }
    ctx.run_logged("wsl", &["--update"])?;
    report_update(ctx, version, "");
    Ok(())
}

/// Compares WSL with the version `before` its own updater ran. `detail` is for the record if
/// nothing changed.
fn report_update(ctx: &mut Context, before: &Version, detail: &str) {
    let new = wsl_version(ctx).unwrap_or_else(|| before.clone());
    if new == *before {
        ctx.ok(&format!("WSL is up to date ({before})."));
        ctx.record("WSL", Status::UpToDate, before.as_str(), detail);
    } else {
        ctx.ok(&format!("WSL updated: {before} -> {new}"));
        let detail = format!("was {before}");
        ctx.record("WSL", Status::Updated, new.as_str(), &detail);
    }
}

/// winget only carries stable WSL, so pre-releases come from WSL's own updater; GitHub's
/// release list tells whether there is a newer one.
fn update_prerelease(ctx: &mut Context, version: &Version) -> Result<()> {
    let latest = ctx
        .github_release("microsoft/WSL", Track::Prerelease)
        .ok()
        .and_then(|release| release["tag_name"].as_str().map(str::to_string));
    match &latest {
        Some(latest)
            if latest
                .parse::<Version>()
                .is_ok_and(|latest| latest <= *version) =>
        {
            ctx.ok(&format!(
                "WSL is up to date ({version}, newest pre-release {latest})."
            ));
            ctx.record("WSL", Status::UpToDate, version.as_str(), "pre-release");
            return Ok(());
        }
        Some(latest) => ctx.info(&format!("Pre-release available: {version} -> {latest}")),
        None => ctx.warn("Could not read WSL's GitHub releases; asking the updater directly."),
    }
    let detail = latest
        .as_ref()
        .map(|latest| format!("-> {latest}"))
        .unwrap_or_default();
    ctx.phase("C) Updating WSL to the pre-release");
    if ctx.dry_run() {
        ctx.act("would run: wsl --update --pre-release");
        ctx.record("WSL", Status::WouldUpdate, version.as_str(), &detail);
        return Ok(());
    }
    ctx.run_logged("wsl", &["--update", "--pre-release"])?;
    report_update(ctx, version, "pre-release");
    Ok(())
}

fn wsl_version(ctx: &Context) -> Option<Version> {
    let run = ctx
        .capture("wsl", &["--version"])
        .filter(|run| run.success())?;
    run.stdout()
        .lines()
        .find(|line| line.contains("WSL"))
        .and_then(Version::find_in)
}
