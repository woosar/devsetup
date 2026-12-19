use anyhow::Result;

use crate::context::Context;
use crate::output::Status;
use crate::programs::{CommandOutput, Programs};
use crate::steps::languages::node::pnpm::{is_standalone_pnpm, standalone_pnpm};
use crate::steps::languages::node::runner::Runner;
use crate::system::Version;

pub fn corepack(ctx: &mut Context, runner: &Runner, elevation_hint: &str) -> Result<()> {
    if ctx.args.no_corepack {
        ctx.out.skip("corepack and pnpm skipped by --no-corepack.");
        return Ok(());
    }
    ctx.out.phase("corepack (+ pnpm)");
    let latest_pnpm = ctx
        .http_json("https://registry.npmjs.org/pnpm/latest")
        .ok()
        .and_then(|meta| meta["version"].as_str().map(str::to_string));
    // A standalone pnpm (its own installer, in PNPM_HOME) is kept standalone; corepack shims
    // on top of it would leave two pnpm installs fighting over PATH order.
    if let Some(location) = ctx
        .programs
        .find("pnpm")
        .filter(|path| is_standalone_pnpm(path))
    {
        return standalone_pnpm(ctx, &location, latest_pnpm.as_deref());
    }
    if ctx.dry_run() {
        let current = runner
            .run(&ctx.programs, "pnpm --version")
            .filter(CommandOutput::success)
            .and_then(|run| Version::find_in(&run.stdout));
        match (&current, &latest_pnpm) {
            (Some(current), Some(latest)) if current.is_tagged(latest) => {
                ctx.out.ok(&format!("pnpm is up to date ({current})."));
                ctx.out
                    .record("pnpm", Status::UpToDate, current.as_str(), "");
            }
            (current, latest) => {
                ctx.out.act("would run: corepack enable");
                ctx.out
                    .act("would run: corepack prepare pnpm@latest --activate");
                let status = if current.is_some() {
                    Status::WouldUpdate
                } else {
                    Status::WouldInstall
                };
                let detail = latest
                    .as_ref()
                    .map(|latest| format!("-> {latest}"))
                    .unwrap_or_else(|| "via corepack".into());
                ctx.out.record(
                    "pnpm",
                    status,
                    current.as_ref().map_or("", Version::as_str),
                    &detail,
                );
            }
        }
        return Ok(());
    }
    ctx.programs.refresh_path(&ctx.platform);
    if runner
        .run(&ctx.programs, "node --version")
        .is_none_or(|run| !run.success())
    {
        ctx.out
            .warn("node is not callable yet; skipping corepack. Open a new terminal and re-run.");
        ctx.out
            .record("pnpm", Status::Skipped, "", "node not on PATH");
        return Ok(());
    }

    // corepack is being unbundled from newer Node builds; npm can always fetch it.
    if runner
        .run(&ctx.programs, "corepack --version")
        .is_none_or(|run| !run.success())
    {
        ctx.out
            .info("corepack is not bundled with this Node build; installing it via npm.");
        let run = runner.run(&ctx.programs, "npm install -g corepack");
        if !run.as_ref().is_some_and(CommandOutput::success) {
            let code = run.map(|run| run.code).unwrap_or(-1);
            ctx.out.fail(&format!(
                "npm install -g corepack failed with exit code {code}."
            ));
            ctx.out.record(
                "corepack",
                Status::Failed,
                "",
                &format!("npm install exit {code}"),
            );
            return Ok(());
        }
        ctx.programs.refresh_path(&ctx.platform);
    }

    ctx.out.info("corepack enable");
    let run = runner.run(&ctx.programs, "corepack enable");
    if !run.as_ref().is_some_and(CommandOutput::success) {
        let code = run.map(|run| run.code).unwrap_or(-1);
        ctx.out
            .fail(&format!("corepack enable failed with exit code {code}."));
        if !elevation_hint.is_empty() {
            ctx.out.fail(elevation_hint);
        }
        ctx.out.record(
            "corepack",
            Status::Failed,
            "",
            &format!("enable exit {code}"),
        );
        return Ok(());
    }
    let corepack_version = runner
        .run(&ctx.programs, "corepack --version")
        .and_then(|run| Version::find_in(&run.stdout))
        .map_or_else(String::new, |version| version.to_string());
    ctx.out
        .ok(&format!("corepack enabled ({corepack_version})."));
    ctx.out
        .record("corepack", Status::UpToDate, &corepack_version, "enabled");

    let pnpm_version = |programs: &Programs| {
        runner
            .run(programs, "pnpm --version")
            .filter(CommandOutput::success)
            .and_then(|run| Version::find_in(&run.stdout))
    };
    let before = pnpm_version(&ctx.programs);
    if let Some(version) = &before {
        ctx.out.info(&format!("pnpm {version} currently active."));
        if ctx.args.skip_updates {
            ctx.out.skip("pnpm update suppressed by --skip-updates.");
            ctx.out
                .record("pnpm", Status::Skipped, version.as_str(), "");
            return Ok(());
        }
    }

    // `prepare --activate` makes the newest pnpm the default for projects without their own
    // "packageManager" pin; it is a no-op when that version is already active.
    ctx.out.info("corepack prepare pnpm@latest --activate");
    let run = runner.run(&ctx.programs, "corepack prepare pnpm@latest --activate");
    if !run.as_ref().is_some_and(CommandOutput::success) {
        let code = run.map(|run| run.code).unwrap_or(-1);
        ctx.out.fail(&format!(
            "corepack prepare pnpm@latest failed with exit code {code}."
        ));
        ctx.out.record(
            "pnpm",
            Status::Failed,
            before.as_ref().map_or("", Version::as_str),
            &format!("prepare exit {code}"),
        );
        return Ok(());
    }
    ctx.programs.refresh_path(&ctx.platform);
    match (before, pnpm_version(&ctx.programs)) {
        (_, None) => {
            ctx.out
                .warn("pnpm was prepared but is not callable yet. Open a new terminal.");
            ctx.out
                .record("pnpm", Status::Installed, "", "restart terminal for PATH");
        }
        (None, Some(after)) => {
            ctx.out.ok(&format!("pnpm {after} installed via corepack."));
            ctx.out
                .record("pnpm", Status::Installed, after.as_str(), "");
        }
        (Some(before), Some(after)) if before == after => {
            ctx.out.ok(&format!("pnpm is up to date ({after})."));
            ctx.out.record("pnpm", Status::UpToDate, after.as_str(), "");
        }
        (Some(before), Some(after)) => {
            ctx.out.ok(&format!("pnpm updated: {before} -> {after}"));
            ctx.out.record(
                "pnpm",
                Status::Updated,
                after.as_str(),
                &format!("was {before}"),
            );
        }
    }
    Ok(())
}
