use anyhow::Result;

use crate::context::Context;
use crate::options::Track;
use crate::output::Status;
use crate::programs::Programs;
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
    ctx.out.phase("A) Checking whether WSL is installed");
    // wsl.exe ships with Windows even without the feature; `wsl --version` succeeding is the real test.
    match wsl_version(&ctx.programs) {
        None => {
            if install(ctx)? == Installation::Incomplete {
                return Ok(());
            }
        }
        Some(version) => {
            ctx.out.ok(&format!("WSL {version} present."));
            if ctx.args.skips_updates() {
                ctx.out.skip("Update check suppressed by --skip-updates.");
                ctx.out.record("WSL", Status::Skipped, version.as_str(), "");
            } else if ctx.args.track(Step::Wsl) == Track::Prerelease {
                ctx.out.phase("B) Checking for a newer WSL pre-release");
                update_prerelease(ctx, &version)?;
            } else {
                ctx.out.phase("B) Checking for a newer WSL release");
                update(ctx, &version)?;
            }
        }
    }

    ctx.out.info("No distro is installed or started. For the Linux setup, run the Linux build of devsetup inside one.");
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
    ctx.out
        .info("WSL is not installed (wsl.exe is only the inbox stub).");
    ctx.out.phase("B) Installing WSL via winget");
    if ctx.dry_run() {
        ctx.out
            .act(&format!("would run: winget install --id {WINGET_ID}"));
        ctx.out.record("WSL", Status::WouldInstall, "", "");
        return Ok(Installation::Incomplete);
    }
    if !ctx.programs.is_elevated() {
        ctx.out
            .warn("Installing WSL requires elevation; Windows will prompt.");
    }
    ctx.packages.install(&ctx.programs, WINGET_ID, &ctx.out)?;
    let Some(version) = wsl_version(&ctx.programs) else {
        ctx.out
            .warn("WSL installed but not active yet. A REBOOT is required before it works.");
        ctx.out
            .record("WSL", Status::Installed, "", "reboot required");
        return Ok(Installation::Incomplete);
    };
    ctx.out.ok(&format!("WSL {version} installed."));
    ctx.out
        .record("WSL", Status::Installed, version.as_str(), "");
    Ok(Installation::Complete)
}

/// Updates WSL through whoever owns it: winget, or WSL's built-in updater.
fn update(ctx: &mut Context, version: &Version) -> Result<()> {
    if !ctx.packages.is_installed(&ctx.programs, WINGET_ID) {
        ctx.out
            .info("Not winget-managed; using the built-in updater.");
        return update_itself(ctx, version);
    }
    if !ctx
        .packages
        .upgrade_available(&ctx.programs, WINGET_ID, &ctx.out)
    {
        ctx.out.ok(&format!("WSL is up to date ({version})."));
        ctx.out
            .record("WSL", Status::UpToDate, version.as_str(), "");
        return Ok(());
    }
    let latest = ctx
        .packages
        .available_version(&ctx.programs, WINGET_ID)
        .unwrap_or_else(|| "newer version".into());
    ctx.out
        .info(&format!("Update available: {version} -> {latest}"));
    ctx.out.phase("C) Updating WSL");
    if ctx.dry_run() {
        ctx.out
            .act(&format!("would run: winget upgrade --id {WINGET_ID}"));
        let detail = format!("-> {latest}");
        ctx.out
            .record("WSL", Status::WouldUpdate, version.as_str(), &detail);
        return Ok(());
    }
    ctx.packages.upgrade(&ctx.programs, WINGET_ID, &ctx.out)?;
    let new = wsl_version(&ctx.programs).map_or(latest, |version| version.to_string());
    ctx.out.ok(&format!("WSL updated: {version} -> {new}"));
    ctx.out
        .record("WSL", Status::Updated, &new, &format!("was {version}"));
    Ok(())
}

fn update_itself(ctx: &mut Context, version: &Version) -> Result<()> {
    if ctx.dry_run() {
        ctx.out.act("would run: wsl --update");
        ctx.out
            .record("WSL", Status::WouldUpdate, version.as_str(), "");
        return Ok(());
    }
    ctx.programs.run_logged(&ctx.out, "wsl", &["--update"])?;
    report_update(ctx, version, "");
    Ok(())
}

/// Compares WSL with the version `before` its own updater ran. `detail` is for the record if
/// nothing changed.
fn report_update(ctx: &mut Context, before: &Version, detail: &str) {
    let new = wsl_version(&ctx.programs).unwrap_or_else(|| before.clone());
    if new == *before {
        ctx.out.ok(&format!("WSL is up to date ({before})."));
        ctx.out
            .record("WSL", Status::UpToDate, before.as_str(), detail);
    } else {
        ctx.out.ok(&format!("WSL updated: {before} -> {new}"));
        let detail = format!("was {before}");
        ctx.out
            .record("WSL", Status::Updated, new.as_str(), &detail);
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
            ctx.out.ok(&format!(
                "WSL is up to date ({version}, newest pre-release {latest})."
            ));
            ctx.out
                .record("WSL", Status::UpToDate, version.as_str(), "pre-release");
            return Ok(());
        }
        Some(latest) => ctx
            .out
            .info(&format!("Pre-release available: {version} -> {latest}")),
        None => ctx
            .out
            .warn("Could not read WSL's GitHub releases; asking the updater directly."),
    }
    let detail = latest
        .as_ref()
        .map(|latest| format!("-> {latest}"))
        .unwrap_or_default();
    ctx.out.phase("C) Updating WSL to the pre-release");
    if ctx.dry_run() {
        ctx.out.act("would run: wsl --update --pre-release");
        ctx.out
            .record("WSL", Status::WouldUpdate, version.as_str(), &detail);
        return Ok(());
    }
    ctx.programs
        .run_logged(&ctx.out, "wsl", &["--update", "--pre-release"])?;
    report_update(ctx, version, "pre-release");
    Ok(())
}

fn wsl_version(programs: &Programs) -> Option<Version> {
    let run = programs
        .capture("wsl", &["--version"])
        .filter(|run| run.success())?;
    run.stdout()
        .lines()
        .find(|line| line.contains("WSL"))
        .and_then(Version::find_in)
}
