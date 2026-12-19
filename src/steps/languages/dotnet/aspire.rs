use anyhow::Result;

use crate::context::Context;
use crate::output::Status;
use crate::programs::Programs;
use crate::system;

fn aspire_version(programs: &Programs) -> Option<String> {
    // `aspire --version` appends a build hash (13.4.6+87fe259e...); keep the semver.
    programs
        .capture("aspire", &["--version"])
        .and_then(|run| {
            run.stdout.lines().next().map(|line| {
                line.split('+')
                    .next()
                    .unwrap_or_default()
                    .trim()
                    .to_string()
            })
        })
        .filter(|version| !version.is_empty())
}

/// The newest Aspire.Cli on NuGet.
fn latest_aspire(ctx: &Context, prerelease: bool) -> Option<String> {
    latest_nuget(ctx, "aspire.cli", prerelease)
}

/// The version of an installed `dotnet new` template package, from `dotnet new uninstall`
/// (which only lists what is installed when called without arguments).
fn installed_template_version(programs: &Programs, package: &str) -> Option<String> {
    let run = programs.capture("dotnet", &["new", "uninstall"])?;
    let mut lines = run.stdout.lines().skip_while(|line| line.trim() != package);
    lines.next()?;
    lines.take(3).find_map(|line| {
        line.trim()
            .strip_prefix("Version:")
            .map(|version| version.trim().to_string())
    })
}

/// The newest version of a NuGet package (`id` in lower case); prereleases only on request.
fn latest_nuget(ctx: &Context, id: &str, prerelease: bool) -> Option<String> {
    let index = ctx
        .http_json(&format!(
            "https://api.nuget.org/v3-flatcontainer/{id}/index.json"
        ))
        .ok()?;
    index["versions"]
        .as_array()?
        .iter()
        .filter_map(|version| version.as_str())
        .filter(|version| prerelease || !version.contains('-'))
        .max_by_key(|version| system::release_order(version))
        .map(str::to_string)
}

pub fn aspire(ctx: &mut Context, prerelease: bool) -> Result<()> {
    ctx.programs.refresh_path(&ctx.platform);
    if ctx.programs.find("dotnet").is_none() {
        ctx.out
            .warn("dotnet not available yet; skipping Aspire tooling. Re-run in a new terminal.");
        return Ok(());
    }
    ctx.out.phase("Aspire tooling (CLI + project templates)");

    // Aspire dropped the workload model in 9.0; a leftover workload causes confusing restore errors.
    let workloads = ctx
        .programs
        .capture("dotnet", &["workload", "list"])
        .map(|run| run.stdout)
        .unwrap_or_default();
    if workloads
        .lines()
        .any(|line| line.trim_start().starts_with("aspire "))
    {
        ctx.out.warn("A legacy \"aspire\" dotnet workload is installed; it has been obsolete since Aspire 9.0.");
        ctx.out
            .warn("Consider removing it: dotnet workload uninstall aspire");
    }

    // `dotnet tool` only considers prereleases when asked to.
    let tool_args = |verb: &'static str| {
        let mut args = vec!["tool", verb, "--global", "Aspire.Cli"];
        if prerelease {
            args.push("--prerelease");
        }
        args
    };
    match aspire_version(&ctx.programs) {
        None => {
            ctx.out.info("aspire CLI not found.");
            if ctx.dry_run() {
                ctx.out.act(&format!(
                    "would run: dotnet {}",
                    tool_args("install").join(" ")
                ));
                ctx.out
                    .record("Aspire", Status::WouldInstall, "", "Aspire.Cli");
            } else {
                let run = ctx
                    .programs
                    .run_logged(&ctx.out, "dotnet", &tool_args("install"))?;
                if run.success() {
                    ctx.programs.refresh_path(&ctx.platform);
                    let version = aspire_version(&ctx.programs).unwrap_or_default();
                    ctx.out.ok(&format!("Aspire CLI installed ({version})."));
                    ctx.out.record("Aspire", Status::Installed, &version, "");
                } else {
                    ctx.out.fail(&format!(
                        "Aspire CLI install failed with exit code {}.",
                        run.code
                    ));
                    ctx.out.record(
                        "Aspire",
                        Status::Failed,
                        "",
                        &format!("tool install exit {}", run.code),
                    );
                }
            }
        }
        Some(_) if ctx.args.skip_updates => ctx
            .out
            .skip("Aspire CLI update suppressed by --skip-updates."),
        Some(before)
            if latest_aspire(ctx, prerelease)
                .is_some_and(|latest| !system::newer_release(&latest, &before)) =>
        {
            ctx.out.ok(&format!("Aspire CLI is up to date ({before})."));
            ctx.out.record("Aspire", Status::UpToDate, &before, "");
        }
        Some(before) => {
            ctx.out.ok(&format!("aspire CLI {before} found"));
            let latest = latest_aspire(ctx, prerelease);
            if let Some(latest) = &latest {
                ctx.out
                    .info(&format!("Update available: {before} -> {latest}"));
            }
            if ctx.dry_run() {
                ctx.out.act(&format!(
                    "would run: dotnet {}",
                    tool_args("update").join(" ")
                ));
                ctx.out.record(
                    "Aspire",
                    Status::WouldUpdate,
                    &before,
                    &latest
                        .map(|latest| format!("-> {latest}"))
                        .unwrap_or_default(),
                );
            } else {
                // `dotnet tool update` is a no-op when current, so it doubles as the check.
                let run = ctx
                    .programs
                    .run_logged(&ctx.out, "dotnet", &tool_args("update"))?;
                let after = aspire_version(&ctx.programs).unwrap_or_else(|| before.clone());
                if !run.success() {
                    ctx.out.fail(&format!(
                        "Aspire CLI update failed with exit code {}.",
                        run.code
                    ));
                    ctx.out.record(
                        "Aspire",
                        Status::Failed,
                        &before,
                        &format!("tool update exit {}", run.code),
                    );
                } else if after == before {
                    ctx.out.ok(&format!("Aspire CLI is up to date ({after})."));
                    ctx.out.record("Aspire", Status::UpToDate, &after, "");
                } else {
                    ctx.out
                        .ok(&format!("Aspire CLI updated: {before} -> {after}"));
                    ctx.out
                        .record("Aspire", Status::Updated, &after, &format!("was {before}"));
                }
            }
        }
    }

    // `dotnet new install` uninstalls and reinstalls even a current pack, so compare first.
    let installed_templates = installed_template_version(&ctx.programs, "Aspire.ProjectTemplates");
    let latest_templates = latest_nuget(ctx, "aspire.projecttemplates", prerelease);
    if let (Some(installed), Some(latest)) = (&installed_templates, &latest_templates)
        && !system::newer_release(latest, installed)
    {
        ctx.out.ok(&format!(
            "Aspire project templates are up to date ({installed})."
        ));
        return Ok(());
    }
    // Pinning the version is the only way `dotnet new install` takes a prerelease.
    let package = match &latest_templates {
        Some(latest) => format!("Aspire.ProjectTemplates::{latest}"),
        None => "Aspire.ProjectTemplates".into(),
    };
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
            run.code
        ));
    }
    Ok(())
}
