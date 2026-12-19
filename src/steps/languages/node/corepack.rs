use anyhow::Result;

use crate::context::Context;
use crate::options::OptionalPart;
use crate::output::Status;
use crate::programs::CommandOutput;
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
    if !ctx.args().includes(OptionalPart::Corepack) {
        ctx.skip("corepack and pnpm skipped by --no-corepack.");
        return Ok(());
    }
    ctx.phase("corepack (+ pnpm)");
    let latest_pnpm = latest_pnpm(ctx);
    // A standalone pnpm (its own installer, in PNPM_HOME) is kept standalone; corepack shims
    // on top of it would leave two pnpm installs fighting over PATH order.
    if let Some(location) = ctx.find("pnpm").filter(|path| is_standalone_pnpm(path)) {
        return standalone_pnpm(ctx, &location, latest_pnpm.as_deref());
    }
    if ctx.dry_run() {
        preview(ctx, runner, latest_pnpm.as_deref());
        return Ok(());
    }
    ctx.refresh_path();
    if !responds(ctx, runner, "node --version") {
        ctx.warn("node is not callable yet; skipping corepack. Open a new terminal and re-run.");
        ctx.record("pnpm", Status::Skipped, "", "node not on PATH");
        return Ok(());
    }
    if let Err(failure) = enable_corepack(ctx, runner, elevation_hint) {
        ctx.record("corepack", Status::Failed, "", &failure);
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
    let current = pnpm_version(ctx, runner);
    if let (Some(current), Some(latest)) = (&current, latest)
        && current.is_tagged(latest)
    {
        ctx.ok(&format!("pnpm is up to date ({current})."));
        ctx.record("pnpm", Status::UpToDate, current.as_str(), "");
        return;
    }
    ctx.act("would run: corepack enable");
    ctx.act("would run: corepack prepare pnpm@latest --activate");
    let status = if current.is_some() {
        Status::WouldUpdate
    } else {
        Status::WouldInstall
    };
    let detail = latest.map_or_else(|| "via corepack".into(), |latest| format!("-> {latest}"));
    let current = current.as_ref().map_or("", Version::as_str);
    ctx.record("pnpm", status, current, &detail);
}

/// Makes corepack available and enables it. The error is the short detail for its record.
fn enable_corepack(ctx: &mut Context, runner: &Runner, elevation_hint: &str) -> Result<(), String> {
    // corepack is being unbundled from newer Node builds; npm can always fetch it.
    if !responds(ctx, runner, "corepack --version") {
        ctx.info("corepack is not bundled with this Node build; installing it via npm.");
        run_checked(ctx, runner, "npm install -g corepack")
            .map_err(|code| format!("npm install exit {code}"))?;
        ctx.refresh_path();
    }

    ctx.info("corepack enable");
    if let Err(code) = run_checked(ctx, runner, "corepack enable") {
        if !elevation_hint.is_empty() {
            ctx.fail(elevation_hint);
        }
        return Err(format!("enable exit {code}"));
    }
    let version = runner
        .run(ctx, "corepack --version")
        .and_then(|run| Version::find_in(run.stdout()));
    let version = version.as_ref().map_or("", Version::as_str);
    ctx.ok(&format!("corepack enabled ({version})."));
    ctx.record("corepack", Status::UpToDate, version, "enabled");
    Ok(())
}

/// Makes the newest pnpm the default for projects without their own "packageManager" pin.
fn activate_pnpm(ctx: &mut Context, runner: &Runner) {
    let before = pnpm_version(ctx, runner);
    if let Some(version) = &before {
        ctx.info(&format!("pnpm {version} currently active."));
        if ctx.args().skips_updates() {
            ctx.skip("pnpm update suppressed by --skip-updates.");
            ctx.record("pnpm", Status::Skipped, version.as_str(), "");
            return;
        }
    }

    // A no-op when that version is already active.
    ctx.info("corepack prepare pnpm@latest --activate");
    if let Err(code) = run_checked(ctx, runner, "corepack prepare pnpm@latest --activate") {
        ctx.record(
            "pnpm",
            Status::Failed,
            before.as_ref().map_or("", Version::as_str),
            &format!("prepare exit {code}"),
        );
        return;
    }
    ctx.refresh_path();
    let after = pnpm_version(ctx, runner);
    report_pnpm(ctx, &PnpmChange::new(before, after));
}

fn report_pnpm(ctx: &mut Context, change: &PnpmChange) {
    match change {
        PnpmChange::NotCallable => {
            ctx.warn("pnpm was prepared but is not callable yet. Open a new terminal.");
            ctx.record("pnpm", Status::Installed, "", "restart terminal for PATH");
        }
        PnpmChange::Installed(version) => {
            ctx.ok(&format!("pnpm {version} installed via corepack."));
            ctx.record("pnpm", Status::Installed, version.as_str(), "");
        }
        PnpmChange::UpToDate(version) => {
            ctx.ok(&format!("pnpm is up to date ({version})."));
            ctx.record("pnpm", Status::UpToDate, version.as_str(), "");
        }
        PnpmChange::Updated { from, to } => {
            ctx.ok(&format!("pnpm updated: {from} -> {to}"));
            ctx.record("pnpm", Status::Updated, to.as_str(), &format!("was {from}"));
        }
    }
}

fn pnpm_version(ctx: &Context, runner: &Runner) -> Option<Version> {
    runner
        .run(ctx, "pnpm --version")
        .filter(CommandOutput::success)
        .and_then(|run| Version::find_in(run.stdout()))
}

/// Whether a `--version` command works.
fn responds(ctx: &Context, runner: &Runner, command: &str) -> bool {
    runner.run(ctx, command).is_some_and(|run| run.success())
}

/// Runs a command that has to succeed. Otherwise it says so and returns the exit code, or -1
/// if the command did not start.
fn run_checked(ctx: &Context, runner: &Runner, command: &str) -> Result<(), i32> {
    let code = match runner.run(ctx, command) {
        Some(run) if run.success() => return Ok(()),
        Some(run) => run.code(),
        None => -1,
    };
    let command = command.trim_end_matches(" --activate");
    ctx.fail(&format!("{command} failed with exit code {code}."));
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
