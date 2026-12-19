use anyhow::Result;

use crate::context::Context;
use crate::data_structures::Step;
use crate::output::Status;
use crate::programs::Programs;
use crate::system::{self, Platform};

const WINGET_ID: &str = "Microsoft.WSL";

/// WSL itself (winget's store package, or `wsl --update` for the inbox one). With
/// `--prerelease wsl` it follows WSL's GitHub pre-releases through `wsl --update --pre-release`.
/// Nothing is started: no distro is installed, the Linux setup is the Linux build's job.
pub struct WslStep;

impl Step for WslStep {
    fn id(&self) -> &'static str {
        "wsl"
    }

    fn label(&self, _ctx: &Context) -> String {
        "WSL (Windows Subsystem for Linux)".into()
    }

    fn supports(&self, platform: &Platform) -> bool {
        platform.is_windows()
    }

    fn offers_prerelease(&self, platform: &Platform) -> bool {
        platform.is_windows()
    }

    fn run(&self, ctx: &mut Context) -> Result<()> {
        ctx.out.phase("A) Checking whether WSL is installed");
        // wsl.exe ships with Windows even without the feature; `wsl --version` succeeding is the real test.
        match wsl_version(&ctx.programs) {
            None => {
                ctx.out
                    .info("WSL is not installed (wsl.exe is only the inbox stub).");
                ctx.out.phase("B) Installing WSL via winget");
                if ctx.dry_run() {
                    ctx.out
                        .act(&format!("would run: winget install --id {WINGET_ID}"));
                    ctx.out.record("WSL", Status::WouldInstall, "", "");
                    return Ok(());
                }
                if !ctx.programs.is_elevated() {
                    ctx.out
                        .warn("Installing WSL requires elevation; Windows will prompt.");
                }
                ctx.packages.install(&ctx.programs, WINGET_ID, &ctx.out)?;
                match wsl_version(&ctx.programs) {
                    Some(version) => {
                        ctx.out.ok(&format!("WSL {version} installed."));
                        ctx.out.record("WSL", Status::Installed, &version, "");
                    }
                    None => {
                        ctx.out.warn("WSL installed but not active yet. A REBOOT is required before it works.");
                        ctx.out
                            .record("WSL", Status::Installed, "", "reboot required");
                        return Ok(());
                    }
                }
            }
            Some(version) if ctx.args.skip_updates => {
                ctx.out.ok(&format!("WSL {version} present."));
                ctx.out.skip("Update check suppressed by --skip-updates.");
                ctx.out.record("WSL", Status::Skipped, &version, "");
            }
            Some(version) if ctx.args.prerelease(self.id()) => {
                ctx.out.ok(&format!("WSL {version} present."));
                ctx.out.phase("B) Checking for a newer WSL pre-release");
                update_prerelease(ctx, &version)?;
            }
            Some(version) => {
                ctx.out.ok(&format!("WSL {version} present."));
                ctx.out.phase("B) Checking for a newer WSL release");
                if ctx.packages.is_installed(&ctx.programs, WINGET_ID) {
                    if ctx
                        .packages
                        .upgrade_available(&ctx.programs, WINGET_ID, &ctx.out)
                    {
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
                            ctx.out.record(
                                "WSL",
                                Status::WouldUpdate,
                                &version,
                                &format!("-> {latest}"),
                            );
                        } else {
                            ctx.packages.upgrade(&ctx.programs, WINGET_ID, &ctx.out)?;
                            let new = wsl_version(&ctx.programs).unwrap_or(latest);
                            ctx.out.ok(&format!("WSL updated: {version} -> {new}"));
                            ctx.out
                                .record("WSL", Status::Updated, &new, &format!("was {version}"));
                        }
                    } else {
                        ctx.out.ok(&format!("WSL is up to date ({version})."));
                        ctx.out.record("WSL", Status::UpToDate, &version, "");
                    }
                } else {
                    ctx.out
                        .info("Not winget-managed; using the built-in updater.");
                    if ctx.dry_run() {
                        ctx.out.act("would run: wsl --update");
                        ctx.out.record("WSL", Status::WouldUpdate, &version, "");
                    } else {
                        ctx.programs.run_logged(&ctx.out, "wsl", &["--update"])?;
                        let new = wsl_version(&ctx.programs).unwrap_or_else(|| version.clone());
                        if new == version {
                            ctx.out.ok(&format!("WSL is up to date ({version})."));
                            ctx.out.record("WSL", Status::UpToDate, &version, "");
                        } else {
                            ctx.out.ok(&format!("WSL updated: {version} -> {new}"));
                            ctx.out
                                .record("WSL", Status::Updated, &new, &format!("was {version}"));
                        }
                    }
                }
            }
        }

        ctx.out.info("No distro is installed or started. For the Linux setup, run the Linux build of devsetup inside one.");
        Ok(())
    }
}

/// winget only carries stable WSL, so pre-releases come from WSL's own updater; GitHub's
/// release list tells whether there is a newer one.
fn update_prerelease(ctx: &mut Context, version: &str) -> Result<()> {
    let latest = ctx
        .github_release("microsoft/WSL", true)
        .ok()
        .and_then(|release| release["tag_name"].as_str().map(str::to_string));
    match &latest {
        Some(latest) if !system::newer_release(latest, version) => {
            ctx.out.ok(&format!(
                "WSL is up to date ({version}, newest pre-release {latest})."
            ));
            ctx.out
                .record("WSL", Status::UpToDate, version, "pre-release");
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
        ctx.out.record("WSL", Status::WouldUpdate, version, &detail);
        return Ok(());
    }
    ctx.programs
        .run_logged(&ctx.out, "wsl", &["--update", "--pre-release"])?;
    let new = wsl_version(&ctx.programs).unwrap_or_else(|| version.to_string());
    if new == version {
        ctx.out.ok(&format!("WSL is up to date ({version})."));
        ctx.out
            .record("WSL", Status::UpToDate, version, "pre-release");
    } else {
        ctx.out.ok(&format!("WSL updated: {version} -> {new}"));
        ctx.out
            .record("WSL", Status::Updated, &new, &format!("was {version}"));
    }
    Ok(())
}

fn wsl_version(programs: &Programs) -> Option<String> {
    let run = programs
        .capture("wsl", &["--version"])
        .filter(|run| run.success())?;
    run.stdout
        .lines()
        .find(|line| line.contains("WSL"))
        .and_then(system::first_version)
}
