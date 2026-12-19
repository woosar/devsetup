use anyhow::Result;

use crate::context::Context;
use crate::options::Track;
use crate::programs::Programs;
use crate::steps::languages::dotnet::aspire::nuget::latest_nuget;
use crate::system::Version;

const PACKAGE: &str = "Aspire.ProjectTemplates";

pub fn aspire_templates(ctx: &mut Context, track: Track) -> Result<()> {
    // `dotnet new install` uninstalls and reinstalls even a current pack, so compare first.
    let installed = installed_template_version(&ctx.programs, PACKAGE);
    let latest = latest_nuget(ctx, &PACKAGE.to_lowercase(), track);
    if let (Some(installed), Some(latest)) = (&installed, &latest)
        && latest <= installed
    {
        ctx.out.ok(&format!(
            "Aspire project templates are up to date ({installed})."
        ));
        return Ok(());
    }
    // Pinning the version is the only way `dotnet new install` takes a prerelease.
    let package = latest.map_or_else(
        || PACKAGE.to_string(),
        |latest| format!("{PACKAGE}::{latest}"),
    );
    if ctx.dry_run() {
        ctx.out
            .act(&format!("would run: dotnet new install {package}"));
        return Ok(());
    }
    let run = ctx
        .programs
        .run_logged(&ctx.out, "dotnet", &["new", "install", &package])?;
    let text = run.combined();
    if run.success() {
        ctx.out.ok("Aspire project templates installed/updated.");
    } else if text.contains("already installed") || text.contains("is already") {
        ctx.out.ok("Aspire project templates already current.");
    } else {
        ctx.out.warn(&format!(
            "Template install returned exit code {}.",
            run.code()
        ));
    }
    Ok(())
}

/// The version of an installed `dotnet new` template package, from `dotnet new uninstall`
/// (which only lists what is installed when called without arguments).
fn installed_template_version(programs: &Programs, package: &str) -> Option<Version> {
    let run = programs.capture("dotnet", &["new", "uninstall"])?;
    let mut lines = run
        .stdout()
        .lines()
        .skip_while(|line| line.trim() != package);
    lines.next()?;
    lines
        .take(3)
        .find_map(|line| line.trim().strip_prefix("Version:")?.parse().ok())
}
