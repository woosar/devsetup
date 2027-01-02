use anyhow::{Result, bail};

use crate::context::Context;
use crate::output::Status;
use crate::programs::CommandOutput;
use crate::system::Version;

const TOOL: &str = "gh-stack";
const REPOSITORY: &str = "github/gh-stack";
/// gh's exit code for a command that needs a login.
const LOGIN_NEEDED: i32 = 4;

/// The GitHub CLI extension for stacked pull requests (`gh stack`). gh refuses every extension
/// command until the user is logged in, so without a login the extension has to wait.
pub fn run(ctx: &mut Context) -> Result<()> {
    ctx.phase("gh-stack (stacked pull requests)");
    if ctx.find("gh").is_none() {
        wait_for_gh(ctx);
        return Ok(());
    }
    let Some(list) = ctx.capture("gh", &["extension", "list"]) else {
        bail!("gh could not be started");
    };
    if list.code() == LOGIN_NEEDED {
        ctx.warn("gh needs a login before it can install extensions.");
        ctx.info("Run `gh auth login`, then devsetup again.");
        ctx.record(TOOL, Status::Skipped, "", "run gh auth login first");
        return Ok(());
    }
    if !list.success() {
        bail!("gh extension list failed: {}", list.stderr().trim());
    }
    match installed_tag(list.stdout()) {
        None => install(ctx),
        Some(tag) => update(ctx, tag),
    }
}

/// gh is missing in a dry run, or not on PATH yet after its installation.
fn wait_for_gh(ctx: &mut Context) {
    if ctx.dry_run() {
        ctx.act(&format!(
            "would run: gh extension install {REPOSITORY} (needs a login)"
        ));
        ctx.record(TOOL, Status::WouldInstall, "", "after gh auth login");
    } else {
        ctx.warn("gh is not callable yet. Open a new terminal and re-run.");
        ctx.record(TOOL, Status::Skipped, "", "gh not on PATH");
    }
}

fn install(ctx: &mut Context) -> Result<()> {
    if ctx.dry_run() {
        ctx.act(&format!("would run: gh extension install {REPOSITORY}"));
        ctx.record(TOOL, Status::WouldInstall, "", "");
        return Ok(());
    }
    run_gh(ctx, &["extension", "install", REPOSITORY])?;
    let version = installed_version(ctx);
    ctx.ok(&format!("{TOOL} {version} installed."));
    ctx.record(TOOL, Status::Installed, &version, "");
    Ok(())
}

fn update(ctx: &mut Context, tag: &str) -> Result<()> {
    ctx.ok(&format!("{TOOL} {tag} is installed."));
    if ctx.args().skips_updates() {
        ctx.skip("Update check suppressed by --skip-updates.");
        ctx.record(TOOL, Status::Skipped, tag, "");
        return Ok(());
    }
    let latest = match ctx.github_latest_tag(REPOSITORY) {
        Ok(latest) => latest,
        Err(_) => {
            ctx.warn("Could not reach GitHub; cannot check for a newer gh-stack.");
            ctx.record(TOOL, Status::Skipped, tag, "GitHub unreachable");
            return Ok(());
        }
    };
    if is_current(tag, &latest) {
        ctx.ok(&format!("{TOOL} is up to date ({tag})."));
        ctx.record(TOOL, Status::UpToDate, tag, "");
        return Ok(());
    }
    ctx.info(&format!("Update available: {tag} -> {latest}"));
    if ctx.dry_run() {
        ctx.act("would run: gh extension upgrade stack");
        ctx.record(TOOL, Status::WouldUpdate, tag, &format!("-> {latest}"));
        return Ok(());
    }
    run_gh(ctx, &["extension", "upgrade", "stack"])?;
    let version = installed_version(ctx);
    ctx.ok(&format!("{TOOL} updated: {tag} -> {version}"));
    ctx.record(TOOL, Status::Updated, &version, &format!("was {tag}"));
    Ok(())
}

fn run_gh(ctx: &Context, args: &[&str]) -> Result<()> {
    let run = ctx.run_logged("gh", args)?;
    if !run.success() {
        bail!("gh {} failed with exit code {}", args.join(" "), run.code());
    }
    Ok(())
}

fn installed_version(ctx: &Context) -> String {
    ctx.capture("gh", &["extension", "list"])
        .filter(CommandOutput::success)
        .and_then(|list| installed_tag(list.stdout()).map(str::to_string))
        .unwrap_or_default()
}

/// The tag in gh-stack's line of `gh extension list`: name, repository and tag, separated by
/// tabs.
#[must_use]
fn installed_tag(list: &str) -> Option<&str> {
    list.lines().find_map(|line| {
        let mut columns = line.split('\t').map(str::trim).skip(1);
        (columns.next()? == REPOSITORY).then(|| columns.next().unwrap_or_default())
    })
}

#[must_use]
fn is_current(installed: &str, latest: &str) -> bool {
    installed
        .parse()
        .is_ok_and(|version: Version| version.is_tagged(latest))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_tag_among_other_extensions() {
        let list = "gh dash\tdlvhdr/gh-dash\tv4.1.0\ngh stack\tgithub/gh-stack\tv0.3.0\n";
        assert_eq!(installed_tag(list), Some("v0.3.0"));
        assert_eq!(installed_tag("gh dash\tdlvhdr/gh-dash\tv4.1.0\n"), None);
        assert_eq!(installed_tag(""), None);
    }

    #[test]
    fn only_the_latest_tag_is_current() {
        assert!(is_current("v0.3.0", "v0.3.0"));
        assert!(!is_current("v0.3.0", "v0.4.0"));
        assert!(!is_current("", "v0.4.0"));
    }
}
