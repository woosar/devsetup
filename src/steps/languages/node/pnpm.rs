use std::fs;
use std::path::Path;

use anyhow::{Result, bail};

use crate::context::Context;
use crate::output::Status;
use crate::system;

/// A pnpm from pnpm's own installer lives in PNPM_HOME (`AppData\Local\pnpm`,
/// `~/.local/share/pnpm`), directly or, since pnpm 12, in its `bin` subfolder.
pub fn is_standalone_pnpm(path: &Path) -> bool {
    path.ancestors()
        .skip(1)
        .take(2)
        .any(|dir| dir.file_name().is_some_and(|name| name == "pnpm"))
}

/// Keeps a standalone pnpm current, and repairs one that no longer starts. Updates go through
/// pnpm's official installer, never `pnpm self-update`: self-updating across a major version
/// on Windows (11 -> 12) leaves the native binary unbuilt and pnpm unable to start.
pub fn standalone_pnpm(ctx: &mut Context, location: &Path, latest: Option<&str>) -> Result<()> {
    let current = ctx.programs.tool_version("pnpm", &["--version"]);
    match &current {
        Some(version) => ctx.out.ok(&format!(
            "standalone pnpm {version} found at {}",
            location.display()
        )),
        None => ctx.out.warn(&format!(
            "standalone pnpm at {} does not start; it needs a reinstall",
            location.display()
        )),
    }
    ctx.out
        .info("corepack is left off, so this pnpm stays the only one on PATH.");
    ctx.out
        .record("corepack", Status::Skipped, "", "standalone pnpm in use");
    let current_text = current.clone().unwrap_or_default();

    match (&current, latest) {
        (Some(_), _) if ctx.args.skip_updates => {
            ctx.out.record("pnpm", Status::Skipped, &current_text, "");
            return Ok(());
        }
        (Some(version), Some(latest)) if system::same_version(version, latest) => {
            ctx.out.ok(&format!("pnpm is up to date ({version})."));
            ctx.out
                .record("pnpm", Status::UpToDate, version, "standalone");
            return Ok(());
        }
        (Some(version), Some(latest)) => ctx
            .out
            .info(&format!("Update available: {version} -> {latest}")),
        (Some(_), None) => ctx
            .out
            .warn("Could not reach the npm registry; updating with the official installer anyway."),
        (None, _) => {}
    }

    let action = if current.is_some() {
        "update"
    } else {
        "repair"
    };
    if ctx.dry_run() {
        ctx.out.act(&format!(
            "would {action} pnpm with the official installer (get.pnpm.io)"
        ));
        let detail = latest
            .map(|latest| format!("-> {latest}"))
            .unwrap_or_else(|| action.to_string());
        ctx.out
            .record("pnpm", Status::WouldUpdate, &current_text, &detail);
        return Ok(());
    }
    run_pnpm_installer(ctx)?;
    ctx.programs.refresh_path(&ctx.platform);

    // Success means pnpm runs again, not merely that the installer exited 0.
    match ctx.programs.tool_version("pnpm", &["--version"]) {
        Some(new) => {
            let detail = if current.is_some() {
                format!("was {current_text}")
            } else {
                "repaired".into()
            };
            ctx.out.ok(&format!("pnpm {new} ready ({detail})"));
            ctx.out.record("pnpm", Status::Updated, &new, &detail);
        }
        None => {
            ctx.out
                .fail("pnpm still does not start after reinstalling it.");
            ctx.out.record(
                "pnpm",
                Status::Failed,
                &current_text,
                "does not start after reinstall",
            );
        }
    }
    Ok(())
}

fn run_pnpm_installer(ctx: &Context) -> Result<()> {
    let run = if ctx.platform.is_windows() {
        ctx.programs.run_logged(
            &ctx.out,
            "powershell",
            &[
                "-NoProfile",
                "-ExecutionPolicy",
                "Bypass",
                "-Command",
                "$ProgressPreference = 'SilentlyContinue'; Invoke-WebRequest https://get.pnpm.io/install.ps1 -UseBasicParsing | Invoke-Expression",
            ],
        )?
    } else {
        let temp = system::temp_dir("pnpm")?;
        let script = temp.join("install.sh");
        let result = ctx
            .download("https://get.pnpm.io/install.sh", &script)
            .and_then(|()| {
                ctx.programs
                    .run_attached("sh", &[&script.to_string_lossy()])
            });
        let _ = fs::remove_dir_all(&temp);
        result?
    };
    if !run.success() {
        bail!("the pnpm installer failed with exit code {}", run.code);
    }
    Ok(())
}
