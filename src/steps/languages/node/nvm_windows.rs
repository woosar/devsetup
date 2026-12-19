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

pub fn run_windows(ctx: &mut Context) -> Result<()> {
    let elevated = ctx.programs.is_elevated();

    if ctx.programs.find("nvm").is_none() {
        ctx.out
            .phase("A) Checking whether nvm (nvm-windows) is installed");
        ctx.out.info("nvm was not found on PATH.");
        ctx.out.phase("B) Installing nvm-windows via winget");
        if ctx.dry_run() {
            ctx.out
                .act(&format!("would run: winget install --id {NVM_WINDOWS_ID}"));
            ctx.out.record("nvm", Status::WouldInstall, "", "");
            ctx.out.act(&format!(
                "would run: nvm install {}, then nvm use",
                ctx.args.node_version
            ));
            ctx.out.record(
                "Node",
                Status::WouldInstall,
                "",
                &ctx.args.node_version.clone(),
            );
            return Ok(());
        }
        ctx.packages
            .install(&ctx.programs, NVM_WINDOWS_ID, &ctx.out)?;
        ctx.programs.refresh_path(&ctx.platform);
        if ctx.programs.find("nvm").is_none() {
            ctx.out.warn(
                "nvm installed, but not yet visible on PATH. Open a new terminal and re-run.",
            );
            ctx.out
                .record("nvm", Status::Installed, "", "restart terminal for PATH");
            return Ok(());
        }
        let version = ctx
            .programs
            .tool_version("nvm", &["version"])
            .map_or_else(String::new, |version| version.to_string());
        ctx.out.ok(&format!("nvm {version} installed."));
        ctx.out.record("nvm", Status::Installed, &version, "");
    } else if !ctx.packages.is_installed(&ctx.programs, NVM_WINDOWS_ID) {
        let version = ctx
            .programs
            .tool_version("nvm", &["version"])
            .map_or_else(String::new, |version| version.to_string());
        ctx.out.ok(&format!("nvm {version} found"));
        ctx.out
            .info("nvm is not winget-managed; leaving the nvm binary itself alone.");
        ctx.out
            .record("nvm", Status::Skipped, &version, "not winget-managed");
    } else {
        ctx.ensure_system_package("nvm", NVM_WINDOWS_ID, "nvm", &["version"])?;
    }

    ctx.programs.refresh_path(&ctx.platform);
    if ctx.programs.find("nvm").is_none() {
        ctx.out
            .warn("nvm not available yet; skipping Node. Re-run in a new terminal.");
        return Ok(());
    }

    ctx.out
        .phase(&format!("Node ({}) via nvm", ctx.args.node_version));
    let target = NodeTarget::resolve(ctx);
    match &target {
        NodeTarget::Release(version) => ctx
            .out
            .info(&format!("Newest matching Node release: {version}")),
        NodeTarget::Requested(_) => ctx
            .out
            .warn("Could not reach nodejs.org; letting nvm resolve the version itself."),
    }
    let installed = nvm_windows_installed(&ctx.programs);
    let active = nvm_windows_active(&ctx.programs);
    if !installed.is_empty() {
        ctx.out.info(&format!(
            "Installed Node versions: {}",
            installed
                .iter()
                .map(Version::as_str)
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }
    ctx.out.info(&format!(
        "Active Node version: {}",
        active.as_ref().map_or("none", Version::as_str)
    ));
    let active_text = active.as_ref().map_or("", Version::as_str);
    let have_target = installed.iter().any(|version| target.is(version));

    if active
        .as_ref()
        .is_some_and(|active| have_target && target.is(active))
    {
        report_node(ctx, active.as_ref(), &target);
    } else if have_target && ctx.args.skip_updates {
        ctx.out.skip(&format!(
            "Node {target} installed but not active; switch suppressed by --skip-updates."
        ));
        ctx.out.record(
            "Node",
            Status::Skipped,
            active_text,
            &format!("target {target} not active"),
        );
    } else if ctx.dry_run() {
        if !have_target {
            ctx.out.act(&format!("would run: nvm install {target}"));
        }
        ctx.out.act(&format!("would run: nvm use {target}"));
        let status = if installed.is_empty() {
            Status::WouldInstall
        } else {
            Status::WouldUpdate
        };
        ctx.out
            .record("Node", status, active_text, &format!("-> {target}"));
    } else {
        if !elevated {
            ctx.out
                .warn("Not elevated. \"nvm use\" swaps a symlink under Program Files and will");
            ctx.out
                .warn("fail without admin rights (or Windows Developer Mode). Trying anyway.");
        }
        if !have_target {
            ctx.programs
                .run_logged(&ctx.out, "nvm", &["install", &target.to_string()])?;
            // nvm-windows reports a failed download in its text and still exits 0.
            if let NodeTarget::Release(version) = &target
                && !nvm_windows_installed(&ctx.programs).contains(version)
            {
                ctx.out.fail(&format!(
                    "nvm install {target} did not produce an installed version."
                ));
                ctx.out
                    .record("Node", Status::Failed, "", &format!("nvm install {target}"));
                return Ok(());
            }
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
        if !now.as_ref().is_some_and(|now| wanted.is(now)) {
            ctx.out.fail(&format!(
                "Node {wanted} is installed but not active (active: {}).",
                now.as_ref().map_or("none", Version::as_str)
            ));
            if !elevated {
                ctx.out.fail("Re-run this step from an elevated terminal.");
            }
            ctx.out.record(
                "Node",
                Status::Failed,
                now.as_ref().map_or("", Version::as_str),
                &format!("nvm use {wanted} did not take"),
            );
            return Ok(());
        }
        report_node(ctx, active.as_ref(), &wanted);
    }

    corepack(
        ctx,
        &Runner::Direct,
        if elevated {
            ""
        } else {
            "It writes shims next to node.exe; re-run elevated."
        },
    )
}
