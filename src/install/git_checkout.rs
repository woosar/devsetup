use std::path::Path;

use anyhow::{Result, bail};

use crate::context::Context;
use crate::output::Status;
use crate::programs::{CommandOutput, capture, run_logged};

/// Clones a git repository, or fast-forwards an existing clone to its upstream.
pub fn ensure_git_checkout(ctx: &mut Context, tool: &str, url: &str, dir: &Path) -> Result<()> {
    let dir_text = dir.to_string_lossy().into_owned();
    if !dir.join(".git").exists() {
        if dir.exists() {
            ctx.out.warn(&format!(
                "{} exists but is not a git checkout — leaving it alone",
                dir.display()
            ));
            ctx.out
                .record(tool, Status::Skipped, "", "not a git checkout");
            return Ok(());
        }
        if ctx.dry_run() {
            ctx.out
                .act(&format!("would run: git clone --depth=1 {url} {dir_text}"));
            ctx.out.record(tool, Status::WouldInstall, "", "");
            return Ok(());
        }
        let run = run_logged(&ctx.out, "git", &["clone", "--depth=1", url, &dir_text])?;
        if !run.success() {
            bail!("git clone of {url} failed with exit code {}", run.code);
        }
        let head = git_head(dir);
        ctx.out.ok(&format!("{tool} cloned into {}", dir.display()));
        ctx.out.record(tool, Status::Installed, &head, "");
        return Ok(());
    }

    let head = git_head(dir);
    ctx.out
        .ok(&format!("{tool} found at {} ({head})", dir.display()));
    if ctx.args.skip_updates {
        ctx.out.record(tool, Status::Skipped, &head, "");
        return Ok(());
    }
    let fetch = capture("git", &["-C", &dir_text, "fetch", "--quiet"]);
    if !fetch.as_ref().is_some_and(CommandOutput::success) {
        ctx.out.warn("git fetch failed; cannot check for updates");
        ctx.out.record(tool, Status::Skipped, &head, "fetch failed");
        return Ok(());
    }
    let behind = capture(
        "git",
        &["-C", &dir_text, "rev-list", "--count", "HEAD..@{u}"],
    )
    .and_then(|run| run.stdout.trim().parse::<u64>().ok())
    .unwrap_or(0);
    if behind == 0 {
        ctx.out.ok(&format!("{tool} is up to date ({head})."));
        ctx.out.record(tool, Status::UpToDate, &head, "");
        return Ok(());
    }
    ctx.out.info(&format!("{behind} new commit(s) upstream"));
    if ctx.dry_run() {
        ctx.out
            .act(&format!("would run: git -C {dir_text} pull --ff-only"));
        ctx.out.record(
            tool,
            Status::WouldUpdate,
            &head,
            &format!("{behind} commits behind"),
        );
        return Ok(());
    }
    let pull = run_logged(
        &ctx.out,
        "git",
        &["-C", &dir_text, "pull", "--ff-only", "--quiet"],
    )?;
    if !pull.success() {
        ctx.out
            .warn("fast-forward failed (local changes in the checkout?); leaving it as is");
        ctx.out
            .record(tool, Status::Skipped, &head, "pull --ff-only failed");
        return Ok(());
    }
    let new = git_head(dir);
    ctx.out.ok(&format!("{tool} updated: {head} -> {new}"));
    ctx.out
        .record(tool, Status::Updated, &new, &format!("was {head}"));
    Ok(())
}

fn git_head(dir: &Path) -> String {
    capture(
        "git",
        &["-C", &dir.to_string_lossy(), "rev-parse", "--short", "HEAD"],
    )
    .map(|run| run.stdout.trim().to_string())
    .unwrap_or_default()
}
