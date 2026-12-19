use anyhow::Result;

use crate::context::Context;
use crate::output::Status;
use crate::programs::Programs;
use crate::steps::languages::node::corepack::corepack;
use crate::steps::languages::node::runner::Runner;
use crate::steps::languages::node::shared::report_node;
use crate::steps::languages::node::target::resolve_target;
use crate::system;

const NVM_WINDOWS_ID: &str = "CoreyButler.NVMforWindows";

fn nvm_windows(programs: &Programs, args: &[&str]) -> Vec<String> {
    programs
        .capture("nvm", args)
        .map(|run| system::clean_lines(&run.combined()))
        .unwrap_or_default()
}

fn nvm_windows_installed(programs: &Programs) -> Vec<String> {
    // "nvm list" marks the active version with "*" and appends "(Currently using ...)".
    nvm_windows(programs, &["list"])
        .iter()
        .filter_map(|line| system::first_version(line.trim_start_matches(['*', ' '])))
        .filter(|version| version.split('.').count() == 3)
        .collect()
}

fn nvm_windows_active(programs: &Programs) -> String {
    nvm_windows(programs, &["current"])
        .iter()
        .find_map(|line| {
            let trimmed = line.trim().trim_start_matches('v');
            (trimmed.split('.').count() == 3
                && trimmed.split('.').all(|part| part.parse::<u64>().is_ok()))
            .then(|| trimmed.to_string())
        })
        .unwrap_or_default()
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
            .unwrap_or_default();
        ctx.out.ok(&format!("nvm {version} installed."));
        ctx.out.record("nvm", Status::Installed, &version, "");
    } else if !ctx.packages.is_installed(&ctx.programs, NVM_WINDOWS_ID) {
        let version = ctx
            .programs
            .tool_version("nvm", &["version"])
            .unwrap_or_default();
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
    let target = match resolve_target(ctx) {
        Some(version) => {
            ctx.out
                .info(&format!("Newest matching Node release: {version}"));
            version
        }
        None => {
            ctx.out
                .warn("Could not reach nodejs.org; letting nvm resolve the version itself.");
            ctx.args.node_version.clone()
        }
    };
    let installed = nvm_windows_installed(&ctx.programs);
    let active = nvm_windows_active(&ctx.programs);
    if !installed.is_empty() {
        ctx.out.info(&format!(
            "Installed Node versions: {}",
            installed.join(", ")
        ));
    }
    ctx.out.info(&format!(
        "Active Node version: {}",
        if active.is_empty() { "none" } else { &active }
    ));
    let have_target = installed.contains(&target);

    if have_target && active == target {
        report_node(ctx, &active, &target);
    } else if have_target && ctx.args.skip_updates {
        ctx.out.skip(&format!(
            "Node {target} installed but not active; switch suppressed by --skip-updates."
        ));
        ctx.out.record(
            "Node",
            Status::Skipped,
            &active,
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
            .record("Node", status, &active, &format!("-> {target}"));
    } else {
        if !elevated {
            ctx.out
                .warn("Not elevated. \"nvm use\" swaps a symlink under Program Files and will");
            ctx.out
                .warn("fail without admin rights (or Windows Developer Mode). Trying anyway.");
        }
        if !have_target {
            ctx.programs
                .run_logged(&ctx.out, "nvm", &["install", &target])?;
            // nvm-windows reports a failed download in its text and still exits 0.
            if target.starts_with(|character: char| character.is_ascii_digit())
                && !nvm_windows_installed(&ctx.programs).contains(&target)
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
        let use_version = if target.starts_with(|character: char| character.is_ascii_digit()) {
            target.clone()
        } else {
            let mut all = nvm_windows_installed(&ctx.programs);
            all.sort_by_key(|version| system::version_parts(version));
            all.pop().unwrap_or(target.clone())
        };
        ctx.programs
            .run_logged(&ctx.out, "nvm", &["use", &use_version])?;
        ctx.programs.refresh_path(&ctx.platform);
        let now = nvm_windows_active(&ctx.programs);
        if now != use_version {
            ctx.out.fail(&format!(
                "Node {use_version} is installed but not active (active: {}).",
                if now.is_empty() { "none" } else { &now }
            ));
            if !elevated {
                ctx.out.fail("Re-run this step from an elevated terminal.");
            }
            ctx.out.record(
                "Node",
                Status::Failed,
                &now,
                &format!("nvm use {use_version} did not take"),
            );
            return Ok(());
        }
        report_node(ctx, &active, &now);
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
