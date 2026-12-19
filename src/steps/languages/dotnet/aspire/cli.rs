use anyhow::Result;

use crate::context::Context;
use crate::options::Track;
use crate::output::Status;
use crate::programs::Programs;
use crate::steps::languages::dotnet::aspire::nuget::latest_nuget;
use crate::system::Version;

/// What to do about an installed Aspire CLI.
#[derive(Debug, Clone, PartialEq, Eq)]
enum CliUpdate {
    UpToDate,
    Available(Version),
    /// NuGet could not be reached; `dotnet tool update` finds out by itself.
    Unknown,
}

impl CliUpdate {
    #[must_use]
    fn new(installed: &Version, latest: Option<Version>) -> Self {
        match latest {
            Some(latest) if latest <= *installed => Self::UpToDate,
            Some(latest) => Self::Available(latest),
            None => Self::Unknown,
        }
    }
}

pub fn aspire_cli(ctx: &mut Context, track: Track) -> Result<()> {
    let Some(installed) = aspire_version(&ctx.programs) else {
        return install(ctx, &tool_args("install", track));
    };
    if ctx.args.skips_updates() {
        ctx.out
            .skip("Aspire CLI update suppressed by --skip-updates.");
        return Ok(());
    }
    let latest = latest_nuget(ctx, "aspire.cli", track);
    let detail = match CliUpdate::new(&installed, latest) {
        CliUpdate::UpToDate => {
            ctx.out
                .ok(&format!("Aspire CLI is up to date ({installed})."));
            ctx.out
                .record("Aspire", Status::UpToDate, installed.as_str(), "");
            return Ok(());
        }
        CliUpdate::Available(latest) => {
            ctx.out.ok(&format!("aspire CLI {installed} found"));
            ctx.out
                .info(&format!("Update available: {installed} -> {latest}"));
            format!("-> {latest}")
        }
        CliUpdate::Unknown => {
            ctx.out.ok(&format!("aspire CLI {installed} found"));
            String::new()
        }
    };
    let args = tool_args("update", track);
    if ctx.dry_run() {
        ctx.out
            .act(&format!("would run: dotnet {}", args.join(" ")));
        ctx.out
            .record("Aspire", Status::WouldUpdate, installed.as_str(), &detail);
        return Ok(());
    }
    update(ctx, &args, &installed)
}

/// `dotnet tool` only considers prereleases when asked to.
#[must_use]
fn tool_args(verb: &'static str, track: Track) -> Vec<&'static str> {
    let mut args = vec!["tool", verb, "--global", "Aspire.Cli"];
    if track == Track::Prerelease {
        args.push("--prerelease");
    }
    args
}

fn install(ctx: &mut Context, args: &[&str]) -> Result<()> {
    ctx.out.info("aspire CLI not found.");
    if ctx.dry_run() {
        ctx.out
            .act(&format!("would run: dotnet {}", args.join(" ")));
        ctx.out
            .record("Aspire", Status::WouldInstall, "", "Aspire.Cli");
        return Ok(());
    }
    let run = ctx.programs.run_logged(&ctx.out, "dotnet", args)?;
    if !run.success() {
        ctx.out.fail(&format!(
            "Aspire CLI install failed with exit code {}.",
            run.code()
        ));
        let detail = format!("tool install exit {}", run.code());
        ctx.out.record("Aspire", Status::Failed, "", &detail);
        return Ok(());
    }
    ctx.programs.refresh_path(&ctx.platform);
    let version = aspire_version(&ctx.programs);
    let version = version.as_ref().map_or("", Version::as_str);
    ctx.out.ok(&format!("Aspire CLI installed ({version})."));
    ctx.out.record("Aspire", Status::Installed, version, "");
    Ok(())
}

/// `dotnet tool update` is a no-op when current, so it doubles as the check.
fn update(ctx: &mut Context, args: &[&str], before: &Version) -> Result<()> {
    let run = ctx.programs.run_logged(&ctx.out, "dotnet", args)?;
    if !run.success() {
        ctx.out.fail(&format!(
            "Aspire CLI update failed with exit code {}.",
            run.code()
        ));
        let detail = format!("tool update exit {}", run.code());
        ctx.out
            .record("Aspire", Status::Failed, before.as_str(), &detail);
        return Ok(());
    }
    let after = aspire_version(&ctx.programs).unwrap_or_else(|| before.clone());
    if after == *before {
        ctx.out.ok(&format!("Aspire CLI is up to date ({after})."));
        ctx.out
            .record("Aspire", Status::UpToDate, after.as_str(), "");
    } else {
        ctx.out
            .ok(&format!("Aspire CLI updated: {before} -> {after}"));
        let detail = format!("was {before}");
        ctx.out
            .record("Aspire", Status::Updated, after.as_str(), &detail);
    }
    Ok(())
}

fn aspire_version(programs: &Programs) -> Option<Version> {
    // `aspire --version` appends a build hash (13.4.6+87fe259e...), which `find_in` leaves out.
    programs
        .capture("aspire", &["--version"])
        .and_then(|run| Version::find_in(run.stdout()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_newer_release_is_an_update() {
        let version = |text: &str| text.parse::<Version>().unwrap();
        let installed = version("13.4.6");
        let update = |latest| CliUpdate::new(&installed, latest);
        assert_eq!(update(Some(version("13.4.6"))), CliUpdate::UpToDate);
        assert_eq!(update(Some(version("13.4.5"))), CliUpdate::UpToDate);
        assert_eq!(
            update(Some(version("13.5.0"))),
            CliUpdate::Available(version("13.5.0"))
        );
        assert_eq!(update(None), CliUpdate::Unknown);
    }
}
