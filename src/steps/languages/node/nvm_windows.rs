use anyhow::Result;

use crate::context::Context;
use crate::output::Status;
use crate::programs::Programs;
use crate::steps::languages::node::corepack::corepack;
use crate::steps::languages::node::runner::Runner;
use crate::steps::languages::node::shared::report_node;
use crate::steps::languages::node::target::{NodeTarget, full_version};
use crate::system::{self, Version};

const NVM_WINDOWS_ID: &str = "CoreyButler.NVMforWindows";

fn nvm_windows(programs: &Programs, args: &[&str]) -> Vec<String> {
    programs
        .capture("nvm", args)
        .map(|run| system::clean_lines(&run.combined()))
        .unwrap_or_default()
}

fn nvm_windows_installed(programs: &Programs) -> Vec<Version> {
    // "nvm list" marks the active version with "*" and appends "(Currently using ...)".
    nvm_windows(programs, &["list"])
        .iter()
        .filter_map(|line| Version::find_in(line.trim_start_matches(['*', ' '])))
        .filter_map(|version| full_version(version.as_str()))
        .collect()
}

fn nvm_windows_active(programs: &Programs) -> Option<Version> {
    nvm_windows(programs, &["current"])
        .iter()
        .find_map(|line| full_version(line.trim().trim_start_matches('v')))
}

/// Whether devsetup runs with admin rights, which `nvm use` needs to swap its symlink under
/// Program Files.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Elevation {
    Elevated,
    Normal,
}

/// How far the target version is from being used.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TargetState {
    NotInstalled,
    Installed,
    Active,
}

impl TargetState {
    #[must_use]
    fn new(installed: &[Version], active: Option<&Version>, target: &NodeTarget) -> Self {
        if !installed.iter().any(|version| target.is(version)) {
            Self::NotInstalled
        } else if active.is_some_and(|active| target.is(active)) {
            Self::Active
        } else {
            Self::Installed
        }
    }
}

/// Whether the part of the step that follows can go on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Progress {
    Continue,
    Stop,
}

pub fn run_windows(ctx: &mut Context) -> Result<()> {
    let elevation = if ctx.programs.is_elevated() {
        Elevation::Elevated
    } else {
        Elevation::Normal
    };
    if ensure_nvm(ctx)? == Progress::Stop || ensure_node(ctx, elevation)? == Progress::Stop {
        return Ok(());
    }
    let elevation_hint = match elevation {
        Elevation::Elevated => "",
        Elevation::Normal => "It writes shims next to node.exe; re-run elevated.",
    };
    corepack(ctx, &Runner::Direct, elevation_hint)
}

fn ensure_nvm(ctx: &mut Context) -> Result<Progress> {
    if ctx.programs.find("nvm").is_none() {
        if install_nvm(ctx)? == Progress::Stop {
            return Ok(Progress::Stop);
        }
    } else if ctx.packages.is_installed(&ctx.programs, NVM_WINDOWS_ID) {
        ctx.ensure_system_package("nvm", NVM_WINDOWS_ID, "nvm", &["version"])?;
    } else {
        let version = nvm_version(&ctx.programs);
        ctx.out.ok(&format!("nvm {version} found"));
        ctx.out
            .info("nvm is not winget-managed; leaving the nvm binary itself alone.");
        ctx.out
            .record("nvm", Status::Skipped, &version, "not winget-managed");
    }

    ctx.programs.refresh_path(&ctx.platform);
    if ctx.programs.find("nvm").is_none() {
        ctx.out
            .warn("nvm not available yet; skipping Node. Re-run in a new terminal.");
        return Ok(Progress::Stop);
    }
    Ok(Progress::Continue)
}

fn install_nvm(ctx: &mut Context) -> Result<Progress> {
    ctx.out
        .phase("A) Checking whether nvm (nvm-windows) is installed");
    ctx.out.info("nvm was not found on PATH.");
    ctx.out.phase("B) Installing nvm-windows via winget");
    if ctx.dry_run() {
        let requested = ctx.args.node_version.clone();
        ctx.out
            .act(&format!("would run: winget install --id {NVM_WINDOWS_ID}"));
        ctx.out.record("nvm", Status::WouldInstall, "", "");
        ctx.out
            .act(&format!("would run: nvm install {requested}, then nvm use"));
        ctx.out.record("Node", Status::WouldInstall, "", &requested);
        return Ok(Progress::Stop);
    }
    ctx.packages
        .install(&ctx.programs, NVM_WINDOWS_ID, &ctx.out)?;
    ctx.programs.refresh_path(&ctx.platform);
    if ctx.programs.find("nvm").is_none() {
        ctx.out
            .warn("nvm installed, but not yet visible on PATH. Open a new terminal and re-run.");
        ctx.out
            .record("nvm", Status::Installed, "", "restart terminal for PATH");
        return Ok(Progress::Stop);
    }
    let version = nvm_version(&ctx.programs);
    ctx.out.ok(&format!("nvm {version} installed."));
    ctx.out.record("nvm", Status::Installed, &version, "");
    Ok(Progress::Continue)
}

fn nvm_version(programs: &Programs) -> String {
    programs
        .tool_version("nvm", &["version"])
        .map_or_else(String::new, |version| version.to_string())
}

fn ensure_node(ctx: &mut Context, elevation: Elevation) -> Result<Progress> {
    ctx.out
        .phase(&format!("Node ({}) via nvm", ctx.args.node_version));
    let target = resolve_target(ctx);
    let installed = nvm_windows_installed(&ctx.programs);
    let active = nvm_windows_active(&ctx.programs);
    if !installed.is_empty() {
        let versions: Vec<&str> = installed.iter().map(Version::as_str).collect();
        ctx.out
            .info(&format!("Installed Node versions: {}", versions.join(", ")));
    }
    ctx.out.info(&format!(
        "Active Node version: {}",
        active.as_ref().map_or("none", Version::as_str)
    ));

    let shown = active.as_ref().map_or("", Version::as_str);
    let state = TargetState::new(&installed, active.as_ref(), &target);
    if state == TargetState::Active {
        report_node(ctx, active.as_ref(), &target);
    } else if state == TargetState::Installed && ctx.args.skip_updates {
        ctx.out.skip(&format!(
            "Node {target} installed but not active; switch suppressed by --skip-updates."
        ));
        ctx.out.record(
            "Node",
            Status::Skipped,
            shown,
            &format!("target {target} not active"),
        );
    } else if ctx.dry_run() {
        if state == TargetState::NotInstalled {
            ctx.out.act(&format!("would run: nvm install {target}"));
        }
        ctx.out.act(&format!("would run: nvm use {target}"));
        let status = if installed.is_empty() {
            Status::WouldInstall
        } else {
            Status::WouldUpdate
        };
        ctx.out
            .record("Node", status, shown, &format!("-> {target}"));
    } else {
        return switch_node(ctx, elevation, state, active.as_ref(), target);
    }
    Ok(Progress::Continue)
}

fn resolve_target(ctx: &Context) -> NodeTarget {
    let target = NodeTarget::resolve(ctx);
    match &target {
        NodeTarget::Release(version) => ctx
            .out
            .info(&format!("Newest matching Node release: {version}")),
        NodeTarget::Requested(_) => ctx
            .out
            .warn("Could not reach nodejs.org; letting nvm resolve the version itself."),
    }
    target
}

fn switch_node(
    ctx: &mut Context,
    elevation: Elevation,
    state: TargetState,
    active: Option<&Version>,
    target: NodeTarget,
) -> Result<Progress> {
    if elevation == Elevation::Normal {
        ctx.out
            .warn("Not elevated. \"nvm use\" swaps a symlink under Program Files and will");
        ctx.out
            .warn("fail without admin rights (or Windows Developer Mode). Trying anyway.");
    }
    if state == TargetState::NotInstalled && install_node(ctx, &target)? == Progress::Stop {
        return Ok(Progress::Stop);
    }
    // `nvm off` leaves the symlink unmanaged and makes `use` a silent no-op.
    ctx.programs.capture("nvm", &["on"]);
    let wanted = match target {
        NodeTarget::Release(_) => target,
        NodeTarget::Requested(_) => nvm_windows_installed(&ctx.programs)
            .into_iter()
            .max()
            .map_or(target, NodeTarget::Release),
    };
    ctx.programs
        .run_logged(&ctx.out, "nvm", &["use", &wanted.to_string()])?;
    ctx.programs.refresh_path(&ctx.platform);

    let now = nvm_windows_active(&ctx.programs);
    if now.as_ref().is_some_and(|now| wanted.is(now)) {
        report_node(ctx, active, &wanted);
        return Ok(Progress::Continue);
    }
    ctx.out.fail(&format!(
        "Node {wanted} is installed but not active (active: {}).",
        now.as_ref().map_or("none", Version::as_str)
    ));
    if elevation == Elevation::Normal {
        ctx.out.fail("Re-run this step from an elevated terminal.");
    }
    ctx.out.record(
        "Node",
        Status::Failed,
        now.as_ref().map_or("", Version::as_str),
        &format!("nvm use {wanted} did not take"),
    );
    Ok(Progress::Stop)
}

fn install_node(ctx: &mut Context, target: &NodeTarget) -> Result<Progress> {
    ctx.programs
        .run_logged(&ctx.out, "nvm", &["install", &target.to_string()])?;
    // nvm-windows reports a failed download in its text and still exits 0.
    if let NodeTarget::Release(version) = target
        && !nvm_windows_installed(&ctx.programs).contains(version)
    {
        ctx.out.fail(&format!(
            "nvm install {target} did not produce an installed version."
        ));
        ctx.out
            .record("Node", Status::Failed, "", &format!("nvm install {target}"));
        return Ok(Progress::Stop);
    }
    Ok(Progress::Continue)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_installed_target_still_has_to_be_active() {
        let version = |text: &str| text.parse::<Version>().unwrap();
        let installed = [version("22.14.0"), version("24.1.0")];
        let active = version("22.14.0");
        let state = |target: &str| {
            let target = NodeTarget::Release(version(target));
            TargetState::new(&installed, Some(&active), &target)
        };
        assert_eq!(state("22.14.0"), TargetState::Active);
        assert_eq!(state("24.1.0"), TargetState::Installed);
        assert_eq!(state("25.0.0"), TargetState::NotInstalled);
    }
}
