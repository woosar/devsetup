use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Result, bail};

use crate::context::Context;
use crate::data_structures::Step;
use crate::output::Status;
use crate::packages::PackageManager;
use crate::programs::{CommandOutput, Programs};
use crate::system::{self, Platform};

const NVM_WINDOWS_ID: &str = "CoreyButler.NVMforWindows";

/// Node through a version manager, then corepack with the newest pnpm on top.
///
/// - Windows: nvm-windows (winget). `nvm use` swaps a symlink under Program Files, which
///   needs elevation or Developer Mode; the step says so instead of failing cryptically.
/// - Linux with mise (Omarchy ships it): `mise use -g node@<version>`.
/// - Other Linux: nvm-sh in `~/.nvm`, installed and updated with its official script.
///
/// The target version comes from nodejs.org/dist/index.json, not from the managers'
/// human-oriented listings.
pub struct NodeStep;

impl Step for NodeStep {
    fn id(&self) -> &'static str {
        "node"
    }

    fn label(&self, ctx: &Context) -> String {
        let manager = if ctx.platform.is_windows() {
            "nvm-windows"
        } else if ctx.programs.find("mise").is_some() {
            "mise"
        } else {
            "nvm"
        };
        format!(
            "Node {} via {manager} (+ corepack, pnpm)",
            ctx.args.node_version
        )
    }

    fn supports(&self, _platform: &Platform) -> bool {
        true
    }

    fn run(&self, ctx: &mut Context) -> Result<()> {
        if ctx.platform.is_windows() {
            run_windows(ctx)
        } else if ctx.programs.find("mise").is_some() {
            run_mise(ctx)
        } else {
            run_nvm_sh(ctx)
        }
    }
}

/// Resolves `latest` / `lts` / an explicit version into `x.y.z`; `None` when nodejs.org is
/// unreachable (the manager then resolves the keyword itself).
fn resolve_target(ctx: &Context) -> Option<String> {
    let requested = ctx
        .args
        .node_version
        .trim()
        .trim_start_matches('v')
        .to_string();
    if is_plain_version(&requested) {
        return Some(requested);
    }
    let index = ctx.http_json("https://nodejs.org/dist/index.json").ok()?;
    let releases = index.as_array()?;
    let lts_only = requested == "lts";
    releases
        .iter()
        // `lts` is false for non-LTS builds and the codename ("Jod") otherwise.
        .filter(|release| !lts_only || release["lts"].as_str().is_some())
        .filter_map(|release| release["version"].as_str())
        .map(|version| version.trim_start_matches('v'))
        // The index also lists prereleases (`27.0.0-alpha.0.1.0`) at the top; the managers
        // do not offer those (nvm answers "not found", exit 3).
        .find(|version| is_plain_version(version))
        .map(str::to_string)
}

/// `x.y.z` with numeric parts only, no prerelease suffix.
fn is_plain_version(version: &str) -> bool {
    version.split('.').count() == 3 && version.split('.').all(|part| part.parse::<u64>().is_ok())
}

fn report_node(ctx: &mut Context, before: &str, now: &str) {
    if before == now {
        ctx.out.ok(&format!("Node {now} is installed and active."));
        ctx.out.record("Node", Status::UpToDate, now, "");
    } else if before.is_empty() {
        ctx.out.ok(&format!("Node {now} installed and active."));
        ctx.out.record("Node", Status::Installed, now, "");
    } else {
        ctx.out.ok(&format!("Node switched: {before} -> {now}"));
        ctx.out
            .record("Node", Status::Updated, now, &format!("was {before}"));
    }
}

// ---------------------------------------------------------------------------
// Windows: nvm-windows
// ---------------------------------------------------------------------------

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

fn run_windows(ctx: &mut Context) -> Result<()> {
    let elevated = ctx.programs.is_elevated();
    let winget = PackageManager::Winget;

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
        winget.install(&ctx.programs, NVM_WINDOWS_ID, &ctx.out)?;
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
    } else if !winget.is_installed(&ctx.programs, NVM_WINDOWS_ID) {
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

// ---------------------------------------------------------------------------
// Linux: mise
// ---------------------------------------------------------------------------

fn run_mise(ctx: &mut Context) -> Result<()> {
    node_prerequisites(ctx)?;
    ctx.out.phase("A) Node is managed by mise");
    let active = ctx
        .programs
        .capture("mise", &["current", "node"])
        .and_then(|run| system::first_version(&run.stdout))
        .unwrap_or_default();
    ctx.out.info(&format!(
        "Global Node version: {}",
        if active.is_empty() { "none" } else { &active }
    ));

    let target = resolve_target(ctx).unwrap_or_else(|| ctx.args.node_version.clone());
    ctx.out.info(&format!("Target Node version: {target}"));
    if !active.is_empty() && system::same_version(&active, &target) {
        report_node(ctx, &active, &active);
    } else if !active.is_empty() && ctx.args.skip_updates {
        ctx.out.skip("Node switch suppressed by --skip-updates.");
        ctx.out.record(
            "Node",
            Status::Skipped,
            &active,
            &format!("target {target}"),
        );
    } else if ctx.dry_run() {
        ctx.out
            .act(&format!("would run: mise use -g node@{target}"));
        let status = if active.is_empty() {
            Status::WouldInstall
        } else {
            Status::WouldUpdate
        };
        ctx.out
            .record("Node", status, &active, &format!("-> {target}"));
    } else {
        let run =
            ctx.programs
                .run_logged(&ctx.out, "mise", &["use", "-g", &format!("node@{target}")])?;
        if !run.success() {
            bail!(
                "mise use -g node@{target} failed with exit code {}",
                run.code
            );
        }
        let now = ctx
            .programs
            .capture("mise", &["current", "node"])
            .and_then(|run| system::first_version(&run.stdout))
            .unwrap_or(target);
        report_node(ctx, &active, &now);
    }

    corepack(ctx, &Runner::Mise, "")?;
    if !ctx.dry_run() {
        ctx.programs.capture("mise", &["reshim"]);
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Linux: nvm-sh
// ---------------------------------------------------------------------------

fn nvm_dir(ctx: &Context) -> PathBuf {
    std::env::var_os("NVM_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| ctx.platform.home.join(".nvm"))
}

/// Runs a bash snippet with nvm loaded (nvm is a shell function, not a program).
fn nvm_shell(programs: &Programs, dir: &Path, script: &str) -> Option<CommandOutput> {
    let full = format!(
        "export NVM_DIR=\"{}\"; . \"$NVM_DIR/nvm.sh\" >/dev/null 2>&1; {script}",
        dir.display()
    );
    programs.capture("bash", &["-c", &full])
}

/// Official Node builds link libatomic, which minimal Debian/Ubuntu systems lack.
fn node_prerequisites(ctx: &mut Context) -> Result<()> {
    ctx.ensure_prerequisites("Node", &["libatomic1"], &[])
}

fn run_nvm_sh(ctx: &mut Context) -> Result<()> {
    node_prerequisites(ctx)?;
    let dir = nvm_dir(ctx);
    ctx.out.phase("A) Checking whether nvm is installed");
    let installed_version = dir
        .join("nvm.sh")
        .is_file()
        .then(|| nvm_shell(&ctx.programs, &dir, "nvm --version"))
        .flatten()
        .and_then(|run| system::first_version(&run.stdout));
    let latest = ctx.github_latest_tag("nvm-sh/nvm");

    match (&installed_version, &latest) {
        (Some(version), _) if ctx.args.skip_updates => {
            ctx.out
                .ok(&format!("nvm {version} found in {}", dir.display()));
            ctx.out.record("nvm", Status::Skipped, version, "");
        }
        (Some(version), Ok(tag)) if system::same_version(version, tag) => {
            ctx.out.ok(&format!("nvm {version} is up to date."));
            ctx.out.record("nvm", Status::UpToDate, version, "");
        }
        (Some(version), Err(_)) => {
            ctx.out
                .warn("Could not reach GitHub; cannot check for a newer nvm.");
            ctx.out
                .record("nvm", Status::Skipped, version, "GitHub unreachable");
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
                    current.as_deref().unwrap_or_default(),
                    &format!("-> {tag}"),
                );
            } else {
                let temp = system::temp_dir("nvm")?;
                let script = temp.join("install.sh");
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
                );
                let _ = fs::remove_dir_all(&temp);
                let run = run?;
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
    let target = resolve_target(ctx).unwrap_or_else(|| ctx.args.node_version.clone());
    ctx.out.info(&format!("Target Node version: {target}"));
    let active = nvm_shell(&ctx.programs, &dir, "nvm version default")
        .and_then(|run| system::first_version(&run.stdout))
        .unwrap_or_default();
    ctx.out.info(&format!(
        "Default Node version: {}",
        if active.is_empty() { "none" } else { &active }
    ));

    if !active.is_empty() && system::same_version(&active, &target) {
        report_node(ctx, &active, &active);
    } else if !active.is_empty() && ctx.args.skip_updates {
        ctx.out.skip("Node switch suppressed by --skip-updates.");
        ctx.out.record(
            "Node",
            Status::Skipped,
            &active,
            &format!("target {target}"),
        );
    } else if ctx.dry_run() {
        ctx.out.act(&format!(
            "would run: nvm install {target} && nvm alias default {target}"
        ));
        let status = if active.is_empty() {
            Status::WouldInstall
        } else {
            Status::WouldUpdate
        };
        ctx.out
            .record("Node", status, &active, &format!("-> {target}"));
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
            .and_then(|run| system::first_version(&run.stdout))
            .unwrap_or(target);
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
            ctx.out.record("Node", Status::Failed, &now, &reason);
            return Ok(());
        }
        report_node(ctx, &active, &now);
    }
    corepack(ctx, &Runner::Nvm(dir), "")
}

// ---------------------------------------------------------------------------
// corepack + pnpm
// ---------------------------------------------------------------------------

/// How to run node-side commands for the active manager.
enum Runner {
    Direct,
    Mise,
    Nvm(PathBuf),
}

impl Runner {
    fn run(&self, programs: &Programs, command: &str) -> Option<CommandOutput> {
        let parts: Vec<&str> = command.split_whitespace().collect();
        match self {
            Runner::Direct => programs.capture(parts[0], &parts[1..]),
            Runner::Mise => {
                let mut args = vec!["exec", "--"];
                args.extend(&parts);
                programs.capture("mise", &args)
            }
            Runner::Nvm(dir) => nvm_shell(
                programs,
                dir,
                &format!("nvm use --silent default >/dev/null; {command}"),
            ),
        }
    }
}

fn corepack(ctx: &mut Context, runner: &Runner, elevation_hint: &str) -> Result<()> {
    if ctx.args.no_corepack {
        ctx.out.skip("corepack and pnpm skipped by --no-corepack.");
        return Ok(());
    }
    ctx.out.phase("corepack (+ pnpm)");
    let latest_pnpm = ctx
        .http_json("https://registry.npmjs.org/pnpm/latest")
        .ok()
        .and_then(|meta| meta["version"].as_str().map(str::to_string));
    // A standalone pnpm (its own installer, in PNPM_HOME) is kept standalone; corepack shims
    // on top of it would leave two pnpm installs fighting over PATH order.
    if let Some(location) = ctx
        .programs
        .find("pnpm")
        .filter(|path| is_standalone_pnpm(path))
    {
        return standalone_pnpm(ctx, &location, latest_pnpm.as_deref());
    }
    if ctx.dry_run() {
        let current = runner
            .run(&ctx.programs, "pnpm --version")
            .filter(CommandOutput::success)
            .and_then(|run| system::first_version(&run.stdout));
        match (&current, &latest_pnpm) {
            (Some(current), Some(latest)) if system::same_version(current, latest) => {
                ctx.out.ok(&format!("pnpm is up to date ({current})."));
                ctx.out.record("pnpm", Status::UpToDate, current, "");
            }
            (current, latest) => {
                ctx.out.act("would run: corepack enable");
                ctx.out
                    .act("would run: corepack prepare pnpm@latest --activate");
                let status = if current.is_some() {
                    Status::WouldUpdate
                } else {
                    Status::WouldInstall
                };
                let detail = latest
                    .as_ref()
                    .map(|latest| format!("-> {latest}"))
                    .unwrap_or_else(|| "via corepack".into());
                ctx.out.record(
                    "pnpm",
                    status,
                    current.as_deref().unwrap_or_default(),
                    &detail,
                );
            }
        }
        return Ok(());
    }
    ctx.programs.refresh_path(&ctx.platform);
    if runner
        .run(&ctx.programs, "node --version")
        .is_none_or(|run| !run.success())
    {
        ctx.out
            .warn("node is not callable yet; skipping corepack. Open a new terminal and re-run.");
        ctx.out
            .record("pnpm", Status::Skipped, "", "node not on PATH");
        return Ok(());
    }

    // corepack is being unbundled from newer Node builds; npm can always fetch it.
    if runner
        .run(&ctx.programs, "corepack --version")
        .is_none_or(|run| !run.success())
    {
        ctx.out
            .info("corepack is not bundled with this Node build; installing it via npm.");
        let run = runner.run(&ctx.programs, "npm install -g corepack");
        if !run.as_ref().is_some_and(CommandOutput::success) {
            let code = run.map(|run| run.code).unwrap_or(-1);
            ctx.out.fail(&format!(
                "npm install -g corepack failed with exit code {code}."
            ));
            ctx.out.record(
                "corepack",
                Status::Failed,
                "",
                &format!("npm install exit {code}"),
            );
            return Ok(());
        }
        ctx.programs.refresh_path(&ctx.platform);
    }

    ctx.out.info("corepack enable");
    let run = runner.run(&ctx.programs, "corepack enable");
    if !run.as_ref().is_some_and(CommandOutput::success) {
        let code = run.map(|run| run.code).unwrap_or(-1);
        ctx.out
            .fail(&format!("corepack enable failed with exit code {code}."));
        if !elevation_hint.is_empty() {
            ctx.out.fail(elevation_hint);
        }
        ctx.out.record(
            "corepack",
            Status::Failed,
            "",
            &format!("enable exit {code}"),
        );
        return Ok(());
    }
    let corepack_version = runner
        .run(&ctx.programs, "corepack --version")
        .and_then(|run| system::first_version(&run.stdout))
        .unwrap_or_default();
    ctx.out
        .ok(&format!("corepack enabled ({corepack_version})."));
    ctx.out
        .record("corepack", Status::UpToDate, &corepack_version, "enabled");

    let pnpm_version = |programs: &Programs| {
        runner
            .run(programs, "pnpm --version")
            .filter(CommandOutput::success)
            .and_then(|run| system::first_version(&run.stdout))
    };
    let before = pnpm_version(&ctx.programs);
    if let Some(version) = &before {
        ctx.out.info(&format!("pnpm {version} currently active."));
        if ctx.args.skip_updates {
            ctx.out.skip("pnpm update suppressed by --skip-updates.");
            ctx.out.record("pnpm", Status::Skipped, version, "");
            return Ok(());
        }
    }

    // `prepare --activate` makes the newest pnpm the default for projects without their own
    // "packageManager" pin; it is a no-op when that version is already active.
    ctx.out.info("corepack prepare pnpm@latest --activate");
    let run = runner.run(&ctx.programs, "corepack prepare pnpm@latest --activate");
    if !run.as_ref().is_some_and(CommandOutput::success) {
        let code = run.map(|run| run.code).unwrap_or(-1);
        ctx.out.fail(&format!(
            "corepack prepare pnpm@latest failed with exit code {code}."
        ));
        ctx.out.record(
            "pnpm",
            Status::Failed,
            before.as_deref().unwrap_or_default(),
            &format!("prepare exit {code}"),
        );
        return Ok(());
    }
    ctx.programs.refresh_path(&ctx.platform);
    match (before, pnpm_version(&ctx.programs)) {
        (_, None) => {
            ctx.out
                .warn("pnpm was prepared but is not callable yet. Open a new terminal.");
            ctx.out
                .record("pnpm", Status::Installed, "", "restart terminal for PATH");
        }
        (None, Some(after)) => {
            ctx.out.ok(&format!("pnpm {after} installed via corepack."));
            ctx.out.record("pnpm", Status::Installed, &after, "");
        }
        (Some(before), Some(after)) if before == after => {
            ctx.out.ok(&format!("pnpm is up to date ({after})."));
            ctx.out.record("pnpm", Status::UpToDate, &after, "");
        }
        (Some(before), Some(after)) => {
            ctx.out.ok(&format!("pnpm updated: {before} -> {after}"));
            ctx.out
                .record("pnpm", Status::Updated, &after, &format!("was {before}"));
        }
    }
    Ok(())
}

/// A pnpm from pnpm's own installer lives in PNPM_HOME (`AppData\Local\pnpm`,
/// `~/.local/share/pnpm`), directly or, since pnpm 12, in its `bin` subfolder.
fn is_standalone_pnpm(path: &Path) -> bool {
    path.ancestors()
        .skip(1)
        .take(2)
        .any(|dir| dir.file_name().is_some_and(|name| name == "pnpm"))
}

/// Keeps a standalone pnpm current, and repairs one that no longer starts. Updates go through
/// pnpm's official installer, never `pnpm self-update`: self-updating across a major version
/// on Windows (11 -> 12) leaves the native binary unbuilt and pnpm unable to start.
fn standalone_pnpm(ctx: &mut Context, location: &Path, latest: Option<&str>) -> Result<()> {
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
