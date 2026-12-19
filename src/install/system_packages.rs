use anyhow::{Result, anyhow};

use crate::context::Context;
use crate::output::Status;
use crate::packages::PackageManager;
use crate::programs::{busy_programs, find_program, refresh_path, tool_version};
use crate::system::install_root;

/// Detect / install / update a tool that comes from the system package manager.
pub fn ensure_system_package(
    ctx: &mut Context,
    tool: &str,
    package: &str,
    program: &str,
    version_args: &[&str],
) -> Result<()> {
    let manager = ctx
        .package_manager
        .ok_or_else(|| anyhow!("no package manager on this platform"))?;
    ctx.out
        .phase(&format!("A) Checking whether {tool} is installed"));
    let found = find_program(program);

    let Some(location) = found else {
        ctx.out.info(&format!("{program} was not found on PATH."));
        ctx.out
            .phase(&format!("B) Installing {tool} via {}", manager.name()));
        if ctx.dry_run() {
            ctx.out
                .act(&format!("would install {package} via {}", manager.name()));
            ctx.out.record(tool, Status::WouldInstall, "", "");
            return Ok(());
        }
        ensure_package_lists(ctx)?;
        manager.install(package, &ctx.out)?;
        refresh_path(&ctx.platform);
        let version = tool_version(program, version_args).unwrap_or_default();
        if find_program(program).is_none() {
            ctx.out.warn(&format!(
                "{tool} installed, but not yet visible on PATH. Open a new terminal."
            ));
            ctx.out
                .record(tool, Status::Installed, "", "restart terminal for PATH");
        } else {
            ctx.out.ok(&format!("{tool} {version} installed."));
            ctx.out.record(tool, Status::Installed, &version, "");
        }
        return Ok(());
    };

    let current = tool_version(program, version_args).unwrap_or_else(|| "unknown".into());
    ctx.out
        .ok(&format!("{tool} {current} found at {}", location.display()));
    if ctx.args.skip_updates {
        ctx.out.skip("Update check suppressed by --skip-updates.");
        ctx.out.record(tool, Status::Skipped, &current, "");
        return Ok(());
    }

    ctx.out
        .phase(&format!("B) Checking for a newer {tool} release"));
    if !manager.is_installed(package) {
        ctx.out.warn(&format!(
            "This {tool} was not installed by {} — leaving it alone to avoid a second copy.",
            manager.name()
        ));
        ctx.out.record(
            tool,
            Status::Skipped,
            &current,
            &format!("not {}-managed", manager.name()),
        );
        return Ok(());
    }
    if manager != PackageManager::Winget && !ctx.dry_run() {
        ensure_package_lists(ctx)?;
    }
    if !manager.upgrade_available(package, &ctx.out) {
        ctx.out.ok(&format!("{tool} is up to date ({current})."));
        ctx.out.record(tool, Status::UpToDate, &current, "");
        return Ok(());
    }
    let latest = manager
        .available_version(package)
        .unwrap_or_else(|| "newer version".into());
    ctx.out
        .info(&format!("Update available: {current} -> {latest}"));

    ctx.out.phase(&format!("C) Updating {tool}"));
    if manager == PackageManager::Pacman {
        ctx.out
            .warn("Arch does not support upgrading single packages (partial upgrade).");
        ctx.out.info(&format!(
            "update the whole system instead: {}",
            manager.upgrade_hint()
        ));
        ctx.out.record(
            tool,
            Status::Skipped,
            &current,
            &format!("-> {latest} via system upgrade"),
        );
        return Ok(());
    }
    let busy = if manager == PackageManager::Winget {
        install_root(&location)
            .map(|root| busy_programs(&root))
            .unwrap_or_default()
    } else {
        String::new()
    };
    if ctx.dry_run() {
        ctx.out
            .act(&format!("would upgrade {package} via {}", manager.name()));
        let note = if busy.is_empty() {
            format!("-> {latest}")
        } else {
            format!("-> {latest} (close first: {busy})")
        };
        ctx.out.record(tool, Status::WouldUpdate, &current, &note);
        return Ok(());
    }
    if !busy.is_empty() {
        ctx.out.warn(&format!(
            "{tool} is in use ({busy}); its installer cannot replace running files."
        ));
        ctx.out
            .info("Close those windows/programs and re-run devsetup to update.");
        ctx.out.record(
            tool,
            Status::Skipped,
            &current,
            &format!("-> {latest} blocked: in use by {busy}"),
        );
        return Ok(());
    }
    manager.upgrade(package, &ctx.out)?;
    refresh_path(&ctx.platform);
    let new = tool_version(program, version_args).unwrap_or_else(|| latest.clone());
    ctx.out.ok(&format!("{tool} updated: {current} -> {new}"));
    ctx.out
        .record(tool, Status::Updated, &new, &format!("was {current}"));
    Ok(())
}

/// Installs the system libraries a toolchain needs at runtime but whose own installer does
/// not provide (e.g. ICU for .NET, libatomic for Node), so minimal systems work too.
pub fn ensure_prerequisites(
    ctx: &mut Context,
    purpose: &str,
    apt: &[&str],
    pacman: &[&str],
) -> Result<()> {
    let Some(manager) = ctx.package_manager else {
        return Ok(());
    };
    let wanted = match manager {
        PackageManager::Apt => apt,
        PackageManager::Pacman => pacman,
        PackageManager::Winget => return Ok(()),
    };
    let missing: Vec<&str> = wanted
        .iter()
        .copied()
        .filter(|package| !manager.is_installed(package))
        .collect();
    if missing.is_empty() {
        return Ok(());
    }
    ctx.out.info(&format!(
        "{purpose} needs system packages: {}",
        missing.join(" ")
    ));
    if ctx.dry_run() {
        ctx.out.act(&format!(
            "would install via {}: {}",
            manager.name(),
            missing.join(" ")
        ));
        return Ok(());
    }
    ensure_package_lists(ctx)?;
    for package in missing {
        manager.install(package, &ctx.out)?;
    }
    Ok(())
}

/// `apt-get update`, at most once per run.
pub fn ensure_package_lists(ctx: &mut Context) -> Result<()> {
    if ctx.apt_refreshed || ctx.package_manager != Some(PackageManager::Apt) {
        return Ok(());
    }
    if let Some(manager) = ctx.package_manager {
        manager.refresh(&ctx.out)?;
    }
    ctx.apt_refreshed = true;
    Ok(())
}
