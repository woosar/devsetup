use std::path::{Path, PathBuf};

use anyhow::{Context as _, Result, bail};

use crate::context::Context;
use crate::output::Status;
use crate::programs::Programs;
use crate::steps::languages::node::corepack::corepack;
use crate::steps::languages::node::runner::{Runner, nvm_shell};
use crate::steps::languages::node::shared::{
    NodeWork, node_prerequisites, report_node, settle_node,
};
use crate::steps::languages::node::target::NodeTarget;
use crate::system::{self, Version};

/// What to do about nvm itself.
#[derive(Debug, Clone, PartialEq, Eq)]
enum NvmAction {
    Keep(Version),
    /// The newest release is unknown, so the installed nvm stays.
    CannotCheck(Version),
    Install {
        tag: String,
    },
    Update {
        from: Version,
        tag: String,
    },
}

impl NvmAction {
    /// Without an installed nvm, it fails if the newest release is unknown.
    fn new(installed: Option<Version>, latest: Result<String>) -> Result<Self> {
        Ok(match (installed, latest) {
            (Some(version), Ok(tag)) if version.is_tagged(&tag) => Self::Keep(version),
            (Some(from), Ok(tag)) => Self::Update { from, tag },
            (Some(version), Err(_)) => Self::CannotCheck(version),
            (None, Ok(tag)) => Self::Install { tag },
            (None, Err(err)) => bail!("cannot determine the newest nvm release: {err:#}"),
        })
    }
}

/// Whether Node can be used after its part of the step.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum NodeHealth {
    Usable,
    Broken,
}

pub fn run_nvm_sh(ctx: &mut Context) -> Result<()> {
    node_prerequisites(ctx)?;
    let dir = nvm_dir(ctx);
    ensure_nvm(ctx, &dir)?;
    if !is_nvm_installed(&dir) {
        return Ok(());
    }
    match ensure_node(ctx, &dir)? {
        NodeHealth::Usable => corepack(ctx, &Runner::Nvm(dir), ""),
        NodeHealth::Broken => Ok(()),
    }
}

fn nvm_dir(ctx: &Context) -> PathBuf {
    ctx.env
        .nvm_dir()
        .unwrap_or_else(|| ctx.platform.home().join(".nvm"))
}

fn is_nvm_installed(dir: &Path) -> bool {
    dir.join("nvm.sh").is_file()
}

fn ensure_nvm(ctx: &mut Context, dir: &Path) -> Result<()> {
    ctx.out.phase("A) Checking whether nvm is installed");
    let installed = is_nvm_installed(dir)
        .then(|| nvm_version(&ctx.programs, dir, "nvm --version"))
        .flatten();
    if let Some(version) = &installed
        && ctx.args.skips_updates()
    {
        ctx.out
            .ok(&format!("nvm {version} found in {}", dir.display()));
        ctx.out.record("nvm", Status::Skipped, version.as_str(), "");
        return Ok(());
    }
    match NvmAction::new(installed, ctx.github_latest_tag("nvm-sh/nvm"))? {
        NvmAction::Keep(version) => {
            ctx.out.ok(&format!("nvm {version} is up to date."));
            ctx.out
                .record("nvm", Status::UpToDate, version.as_str(), "");
            Ok(())
        }
        NvmAction::CannotCheck(version) => {
            ctx.out
                .warn("Could not reach GitHub; cannot check for a newer nvm.");
            ctx.out.record(
                "nvm",
                Status::Skipped,
                version.as_str(),
                "GitHub unreachable",
            );
            Ok(())
        }
        NvmAction::Install { tag } => {
            ctx.out.phase(&format!("B) Installing nvm {tag}"));
            if ctx.dry_run() {
                preview_nvm(ctx, Status::WouldInstall, "", &tag);
                return Ok(());
            }
            install_nvm(ctx, dir, &tag, Status::Installed)
        }
        NvmAction::Update { from, tag } => {
            ctx.out.phase(&format!("B) Updating nvm {tag}"));
            if ctx.dry_run() {
                preview_nvm(ctx, Status::WouldUpdate, from.as_str(), &tag);
                return Ok(());
            }
            install_nvm(ctx, dir, &tag, Status::Updated)
        }
    }
}

fn preview_nvm(ctx: &mut Context, status: Status, current: &str, tag: &str) {
    ctx.out
        .act(&format!("would run the nvm {tag} install script"));
    ctx.out.record("nvm", status, current, &format!("-> {tag}"));
}

/// Runs nvm's own install script, which also updates an existing nvm.
fn install_nvm(ctx: &mut Context, dir: &Path, tag: &str, status: Status) -> Result<()> {
    let temp = system::scratch_dir("nvm")?;
    let script = temp.path().join("install.sh");
    ctx.download(
        &format!("https://raw.githubusercontent.com/nvm-sh/nvm/{tag}/install.sh"),
        &script,
    )?;
    // PROFILE=/dev/null: the shell-config step owns the rc files.
    let run = ctx.programs.run_attached_with_env(
        "bash",
        &[&script.to_string_lossy()],
        &[
            ("PROFILE", "/dev/null"),
            ("NVM_DIR", &dir.to_string_lossy()),
        ],
    )?;
    if !run.success() {
        bail!(
            "the nvm install script failed with exit code {}",
            run.code()
        );
    }
    ctx.out.ok(&format!("nvm {tag} ready in {}", dir.display()));
    ctx.out.record("nvm", status, tag, "");
    Ok(())
}

fn ensure_node(ctx: &mut Context, dir: &Path) -> Result<NodeHealth> {
    ctx.out
        .phase(&format!("Node ({}) via nvm", ctx.args.node()));
    let target = NodeTarget::resolve(ctx);
    ctx.out.info(&format!("Target Node version: {target}"));
    let active = nvm_version(&ctx.programs, dir, "nvm version default");
    ctx.out.info(&format!(
        "Default Node version: {}",
        active.as_ref().map_or("none", Version::as_str)
    ));
    let command = format!("nvm install {target} && nvm alias default {target}");
    match settle_node(ctx, active.as_ref(), &target, &command) {
        NodeWork::Settled => Ok(NodeHealth::Usable),
        NodeWork::Switch => switch_node(ctx, dir, active.as_ref(), target, &command),
    }
}

fn switch_node(
    ctx: &mut Context,
    dir: &Path,
    active: Option<&Version>,
    target: NodeTarget,
    command: &str,
) -> Result<NodeHealth> {
    ctx.out.info(&format!("nvm install {target}"));
    let run = nvm_shell(&ctx.programs, dir, command).context("bash could not be started")?;
    for line in system::clean_lines(&run.combined()) {
        ctx.out.info(&format!("  {line}"));
    }
    if !run.success() {
        bail!("nvm install {target} failed with exit code {}", run.code());
    }
    let now =
        nvm_version(&ctx.programs, dir, "nvm version default").map_or(target, NodeTarget::Release);
    if let Err(reason) = start_node(&ctx.programs, dir) {
        ctx.out.fail(&format!(
            "Node {now} is installed but does not start: {reason}"
        ));
        ctx.out
            .record("Node", Status::Failed, &now.to_string(), &reason);
        return Ok(NodeHealth::Broken);
    }
    report_node(ctx, active, &now);
    Ok(NodeHealth::Usable)
}

/// A build can install fine and still not start (e.g. a missing shared library). Returns what
/// it said in that case.
fn start_node(programs: &Programs, dir: &Path) -> Result<(), String> {
    let script = "nvm use --silent default >/dev/null; node --version";
    match nvm_shell(programs, dir, script) {
        Some(run) if run.success() => Ok(()),
        Some(run) => Err(run.stderr().trim().to_string()),
        None => Err(String::new()),
    }
}

/// The version that an nvm command prints.
fn nvm_version(programs: &Programs, dir: &Path, command: &str) -> Option<Version> {
    nvm_shell(programs, dir, command).and_then(|run| Version::find_in(run.stdout()))
}

#[cfg(test)]
mod tests {
    use anyhow::anyhow;

    use super::*;

    fn action(installed: Option<&str>, latest: Result<String>) -> Result<NvmAction> {
        NvmAction::new(installed.map(|version| version.parse().unwrap()), latest)
    }

    #[test]
    fn the_newest_release_decides_about_nvm() {
        let latest = || Ok("v0.40.3".to_string());
        let version = |text: &str| text.parse::<Version>().unwrap();
        assert_eq!(
            action(Some("0.40.3"), latest()).unwrap(),
            NvmAction::Keep(version("0.40.3"))
        );
        assert_eq!(
            action(Some("0.39.7"), latest()).unwrap(),
            NvmAction::Update {
                from: version("0.39.7"),
                tag: "v0.40.3".into()
            }
        );
        assert_eq!(
            action(None, latest()).unwrap(),
            NvmAction::Install {
                tag: "v0.40.3".into()
            }
        );
    }

    #[test]
    fn without_github_only_an_installed_nvm_is_enough() {
        let offline = || Err(anyhow!("offline"));
        assert_eq!(
            action(Some("0.40.3"), offline()).unwrap(),
            NvmAction::CannotCheck("0.40.3".parse().unwrap())
        );
        assert!(action(None, offline()).is_err());
    }
}
