use anyhow::Result;

use crate::context::Context;
use crate::options::OptionalPart;
use crate::output::Status;
use crate::programs::{CommandOutput, Programs};
use crate::steps::languages::node::pnpm::{is_standalone_pnpm, standalone_pnpm};
use crate::steps::languages::node::runner::Runner;
use crate::system::Version;

/// What happened to pnpm between two looks at its version.
#[derive(Debug, Clone, PartialEq, Eq)]
enum PnpmChange {
    NotCallable,
    Installed(Version),
    UpToDate(Version),
    Updated { from: Version, to: Version },
}

impl PnpmChange {
    #[must_use]
    fn new(before: Option<Version>, after: Option<Version>) -> Self {
        match (before, after) {
            (_, None) => Self::NotCallable,
            (None, Some(after)) => Self::Installed(after),
            (Some(before), Some(after)) if before == after => Self::UpToDate(after),
            (Some(from), Some(to)) => Self::Updated { from, to },
        }
    }
}

pub fn corepack(ctx: &mut Context, runner: &Runner, elevation_hint: &str) -> Result<()> {
    if !ctx.args.includes(OptionalPart::Corepack) {
        ctx.out.skip("corepack and pnpm skipped by --no-corepack.");
        return Ok(());
    }
    ctx.out.phase("corepack (+ pnpm)");
    let latest_pnpm = latest_pnpm(ctx);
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
        preview(ctx, runner, latest_pnpm.as_deref());
        return Ok(());
    }
    ctx.programs.refresh_path(&ctx.platform);
    if !responds(ctx, runner, "node --version") {
        ctx.out
            .warn("node is not callable yet; skipping corepack. Open a new terminal and re-run.");
        ctx.out
            .record("pnpm", Status::Skipped, "", "node not on PATH");
        return Ok(());
    }
    if let Err(failure) = enable_corepack(ctx, runner, elevation_hint) {
        ctx.out.record("corepack", Status::Failed, "", &failure);
        return Ok(());
    }
    activate_pnpm(ctx, runner);
    Ok(())
}

fn latest_pnpm(ctx: &Context) -> Option<String> {
    ctx.http_json("https://registry.npmjs.org/pnpm/latest")
        .ok()
        .and_then(|meta| meta["version"].as_str().map(str::to_string))
}

fn preview(ctx: &mut Context, runner: &Runner, latest: Option<&str>) {
    let current = pnpm_version(&ctx.programs, runner);
    if let (Some(current), Some(latest)) = (&current, latest)
        && current.is_tagged(latest)
    {
        ctx.out.ok(&format!("pnpm is up to date ({current})."));
        ctx.out
            .record("pnpm", Status::UpToDate, current.as_str(), "");
        return;
    }
    ctx.out.act("would run: corepack enable");
    ctx.out
        .act("would run: corepack prepare pnpm@latest --activate");
    let status = if current.is_some() {
        Status::WouldUpdate
    } else {
        Status::WouldInstall
    };
    let detail = latest.map_or_else(|| "via corepack".into(), |latest| format!("-> {latest}"));
    let current = current.as_ref().map_or("", Version::as_str);
    ctx.out.record("pnpm", status, current, &detail);
}

/// Makes corepack available and enables it. The error is the short detail for its record.
fn enable_corepack(ctx: &mut Context, runner: &Runner, elevation_hint: &str) -> Result<(), String> {
    // corepack is being unbundled from newer Node builds; npm can always fetch it.
    if !responds(ctx, runner, "corepack --version") {
        ctx.out
            .info("corepack is not bundled with this Node build; installing it via npm.");
        run_checked(ctx, runner, "npm install -g corepack")
            .map_err(|code| format!("npm install exit {code}"))?;
        ctx.programs.refresh_path(&ctx.platform);
    }

    ctx.out.info("corepack enable");
    if let Err(code) = run_checked(ctx, runner, "corepack enable") {
        if !elevation_hint.is_empty() {
            ctx.out.fail(elevation_hint);
        }
        return Err(format!("enable exit {code}"));
    }
    let version = runner
        .run(&ctx.programs, "corepack --version")
        .and_then(|run| Version::find_in(run.stdout()));
    let version = version.as_ref().map_or("", Version::as_str);
    ctx.out.ok(&format!("corepack enabled ({version})."));
    ctx.out
        .record("corepack", Status::UpToDate, version, "enabled");
    Ok(())
}

/// Makes the newest pnpm the default for projects without their own "packageManager" pin.
fn activate_pnpm(ctx: &mut Context, runner: &Runner) {
    let before = pnpm_version(&ctx.programs, runner);
    if let Some(version) = &before {
        ctx.out.info(&format!("pnpm {version} currently active."));
        if ctx.args.skips_updates() {
            ctx.out.skip("pnpm update suppressed by --skip-updates.");
            ctx.out
                .record("pnpm", Status::Skipped, version.as_str(), "");
            return;
        }
    }

    // A no-op when that version is already active.
    ctx.out.info("corepack prepare pnpm@latest --activate");
    if let Err(code) = run_checked(ctx, runner, "corepack prepare pnpm@latest --activate") {
        ctx.out.record(
            "pnpm",
            Status::Failed,
            before.as_ref().map_or("", Version::as_str),
            &format!("prepare exit {code}"),
        );
        return;
    }
    ctx.programs.refresh_path(&ctx.platform);
    let after = pnpm_version(&ctx.programs, runner);
    report_pnpm(ctx, &PnpmChange::new(before, after));
}

fn report_pnpm(ctx: &mut Context, change: &PnpmChange) {
    match change {
        PnpmChange::NotCallable => {
            ctx.out
                .warn("pnpm was prepared but is not callable yet. Open a new terminal.");
            ctx.out
                .record("pnpm", Status::Installed, "", "restart terminal for PATH");
        }
        PnpmChange::Installed(version) => {
            ctx.out
                .ok(&format!("pnpm {version} installed via corepack."));
            ctx.out
                .record("pnpm", Status::Installed, version.as_str(), "");
        }
        PnpmChange::UpToDate(version) => {
            ctx.out.ok(&format!("pnpm is up to date ({version})."));
            ctx.out
                .record("pnpm", Status::UpToDate, version.as_str(), "");
        }
        PnpmChange::Updated { from, to } => {
            ctx.out.ok(&format!("pnpm updated: {from} -> {to}"));
            ctx.out
                .record("pnpm", Status::Updated, to.as_str(), &format!("was {from}"));
        }
    }
}

fn pnpm_version(programs: &Programs, runner: &Runner) -> Option<Version> {
    runner
        .run(programs, "pnpm --version")
        .filter(CommandOutput::success)
        .and_then(|run| Version::find_in(run.stdout()))
}

/// Whether a `--version` command works.
fn responds(ctx: &Context, runner: &Runner, command: &str) -> bool {
    runner
        .run(&ctx.programs, command)
        .is_some_and(|run| run.success())
}

/// Runs a command that has to succeed. Otherwise it says so and returns the exit code, or -1
/// if the command did not start.
fn run_checked(ctx: &Context, runner: &Runner, command: &str) -> Result<(), i32> {
    let code = match runner.run(&ctx.programs, command) {
        Some(run) if run.success() => return Ok(()),
        Some(run) => run.code(),
        None => -1,
    };
    let command = command.trim_end_matches(" --activate");
    ctx.out
        .fail(&format!("{command} failed with exit code {code}."));
    Err(code)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_looks_at_pnpm_tell_what_changed() {
        let version = |text: &str| text.parse::<Version>().unwrap();
        let (old, new) = (version("11.2.0"), version("12.0.0"));
        assert_eq!(
            PnpmChange::new(Some(old.clone()), None),
            PnpmChange::NotCallable
        );
        assert_eq!(
            PnpmChange::new(None, Some(new.clone())),
            PnpmChange::Installed(new.clone())
        );
        assert_eq!(
            PnpmChange::new(Some(new.clone()), Some(new.clone())),
            PnpmChange::UpToDate(new.clone())
        );
        assert_eq!(
            PnpmChange::new(Some(old.clone()), Some(new.clone())),
            PnpmChange::Updated { from: old, to: new }
        );
    }
}
