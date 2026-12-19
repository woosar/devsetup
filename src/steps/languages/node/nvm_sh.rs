use std::path::PathBuf;

use anyhow::{Result, bail};

use crate::context::Context;
use crate::output::Status;
use crate::programs::CommandOutput;
use crate::steps::languages::node::corepack::corepack;
use crate::steps::languages::node::runner::{Runner, nvm_shell};
use crate::steps::languages::node::shared::{node_prerequisites, report_node};
use crate::steps::languages::node::target::NodeTarget;
use crate::system::{self, Version};

fn nvm_dir(ctx: &Context) -> PathBuf {
    std::env::var_os("NVM_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| ctx.platform.home.join(".nvm"))
}

pub fn run_nvm_sh(ctx: &mut Context) -> Result<()> {
    node_prerequisites(ctx)?;
    let dir = nvm_dir(ctx);
    ctx.out.phase("A) Checking whether nvm is installed");
    let installed_version = dir
        .join("nvm.sh")
        .is_file()
        .then(|| nvm_shell(&ctx.programs, &dir, "nvm --version"))
        .flatten()
        .and_then(|run| Version::find_in(&run.stdout));
    let latest = ctx.github_latest_tag("nvm-sh/nvm");

    match (&installed_version, &latest) {
        (Some(version), _) if ctx.args.skip_updates => {
            ctx.out
                .ok(&format!("nvm {version} found in {}", dir.display()));
            ctx.out.record("nvm", Status::Skipped, version.as_str(), "");
        }
        (Some(version), Ok(tag)) if version.is_tagged(tag) => {
            ctx.out.ok(&format!("nvm {version} is up to date."));
            ctx.out
                .record("nvm", Status::UpToDate, version.as_str(), "");
        }
        (Some(version), Err(_)) => {
            ctx.out
                .warn("Could not reach GitHub; cannot check for a newer nvm.");
            ctx.out.record(
                "nvm",
                Status::Skipped,
                version.as_str(),
                "GitHub unreachable",
            );
        }
        (_, Err(err)) => bail!("cannot determine the newest nvm release: {err:#}"),
        (current, Ok(tag)) => {
            let verb = if current.is_some() {
                "Updating"
            } else {
                "Installing"
            };
            ctx.out.phase(&format!("B) {verb} nvm {tag}"));
            if ctx.dry_run() {
                ctx.out
                    .act(&format!("would run the nvm {tag} install script"));
                let status = if current.is_some() {
                    Status::WouldUpdate
                } else {
                    Status::WouldInstall
                };
                ctx.out.record(
                    "nvm",
                    status,
                    current.as_ref().map_or("", Version::as_str),
                    &format!("-> {tag}"),
                );
            } else {
                let temp = system::scratch_dir("nvm")?;
                let script = temp.path().join("install.sh");
                ctx.download(
                    &format!("https://raw.githubusercontent.com/nvm-sh/nvm/{tag}/install.sh"),
                    &script,
                )?;
                // PROFILE=/dev/null: the shell-config step owns the rc files.
                let dir_text = dir.to_string_lossy().into_owned();
                let run = ctx.programs.run_attached_with_env(
                    "bash",
                    &[&script.to_string_lossy()],
                    &[("PROFILE", "/dev/null"), ("NVM_DIR", &dir_text)],
                )?;
                if !run.success() {
                    bail!("the nvm install script failed with exit code {}", run.code);
                }
                let status = if current.is_some() {
                    Status::Updated
                } else {
                    Status::Installed
                };
                ctx.out.ok(&format!("nvm {tag} ready in {}", dir.display()));
                ctx.out.record("nvm", status, tag, "");
            }
        }
    }

    if !dir.join("nvm.sh").is_file() {
        return Ok(());
    }
    ctx.out
        .phase(&format!("Node ({}) via nvm", ctx.args.node_version));
    let target = NodeTarget::resolve(ctx);
    ctx.out.info(&format!("Target Node version: {target}"));
    let active = nvm_shell(&ctx.programs, &dir, "nvm version default")
        .and_then(|run| Version::find_in(&run.stdout));
    let active_text = active.as_ref().map_or("", Version::as_str);
    ctx.out.info(&format!(
        "Default Node version: {}",
        active.as_ref().map_or("none", Version::as_str)
    ));

    if active.as_ref().is_some_and(|active| target.is(active)) {
        report_node(ctx, active.as_ref(), &target);
    } else if active.is_some() && ctx.args.skip_updates {
        ctx.out.skip("Node switch suppressed by --skip-updates.");
        ctx.out.record(
            "Node",
            Status::Skipped,
            active_text,
            &format!("target {target}"),
        );
    } else if ctx.dry_run() {
        ctx.out.act(&format!(
            "would run: nvm install {target} && nvm alias default {target}"
        ));
        let status = if active.is_none() {
            Status::WouldInstall
        } else {
            Status::WouldUpdate
        };
        ctx.out
            .record("Node", status, active_text, &format!("-> {target}"));
    } else {
        ctx.out.info(&format!("nvm install {target}"));
        let run = nvm_shell(
            &ctx.programs,
            &dir,
            &format!("nvm install {target} && nvm alias default {target}"),
        );
        let run = run.ok_or_else(|| anyhow::anyhow!("bash could not be started"))?;
        for line in system::clean_lines(&run.combined()) {
            ctx.out.info(&format!("  {line}"));
        }
        if !run.success() {
            bail!("nvm install {target} failed with exit code {}", run.code);
        }
        let now = nvm_shell(&ctx.programs, &dir, "nvm version default")
            .and_then(|run| Version::find_in(&run.stdout))
            .map_or(target, NodeTarget::Release);
        // A build can install fine and still not start (e.g. a missing shared library).
        let check = nvm_shell(
            &ctx.programs,
            &dir,
            "nvm use --silent default >/dev/null; node --version",
        );
        if !check.as_ref().is_some_and(CommandOutput::success) {
            let reason = check
                .map(|run| run.stderr.trim().to_string())
                .unwrap_or_default();
            ctx.out.fail(&format!(
                "Node {now} is installed but does not start: {reason}"
            ));
            ctx.out
                .record("Node", Status::Failed, &now.to_string(), &reason);
            return Ok(());
        }
        report_node(ctx, active.as_ref(), &now);
    }
    corepack(ctx, &Runner::Nvm(dir), "")
}
