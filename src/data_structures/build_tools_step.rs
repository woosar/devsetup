use std::path::PathBuf;

use anyhow::{Result, anyhow, bail};
use serde_json::Value;

use crate::context::Context;
use crate::data_structures::Step;
use crate::output::Status;
use crate::packages::PackageManager;
use crate::programs::Programs;
use crate::system::Platform;

/// Visual Studio Build Tools 2026. Older Build Tools or a full Visual Studio with the C++
/// workload satisfy the step too; only this one is installed when nothing is there.
const WINGET_ID: &str = "Microsoft.VisualStudio.BuildTools";
const VC_WORKLOAD: &str = "Microsoft.VisualStudio.Workload.VCTools";
/// The MSVC compiler + linker for x64 / x86; what `cc`, `link.exe` and CMake look for.
const VC_COMPONENT: &str = "Microsoft.VisualStudio.Component.VC.Tools.x86.x64";
const BUILD_TOOLS_PRODUCT: &str = "Microsoft.VisualStudio.Product.BuildTools";

/// The native C/C++ toolchain that compilers and native package builds link through:
/// `build-essential` (apt) / `base-devel` (pacman), and on Windows the MSVC Build Tools
/// with the C++ workload and a Windows SDK.
pub struct BuildToolsStep;

impl Step for BuildToolsStep {
    fn id(&self) -> &'static str {
        "build"
    }

    fn label(&self, ctx: &Context) -> String {
        match ctx.package_manager {
            Some(PackageManager::Apt) => "Build essentials (build-essential)".into(),
            Some(PackageManager::Pacman) => "Build essentials (base-devel)".into(),
            _ => "Build essentials (MSVC Build Tools, C++ workload)".into(),
        }
    }

    fn supports(&self, _platform: &Platform) -> bool {
        true
    }

    fn run(&self, ctx: &mut Context) -> Result<()> {
        if ctx.platform.is_windows() {
            run_windows(ctx)
        } else {
            run_linux(ctx)
        }
    }
}

/// Installs the meta package. Its contents (gcc, make, binutils) are ordinary system
/// packages, so the system upgrade keeps them current.
fn run_linux(ctx: &mut Context) -> Result<()> {
    let manager = ctx
        .package_manager
        .ok_or_else(|| anyhow!("no package manager on this platform"))?;
    let package = match manager {
        PackageManager::Apt => "build-essential",
        PackageManager::Pacman => "base-devel",
        PackageManager::Winget => bail!("not a Linux package manager"),
    };
    ctx.out
        .phase(&format!("A) Checking whether {package} is installed"));
    if manager.is_installed(&ctx.programs, package) {
        let gcc = gcc_version(&ctx.programs);
        ctx.out.ok(&format!("{package} installed (gcc {gcc})."));
        ctx.out.info(&format!(
            "gcc, make and binutils are updated with the system: {}",
            manager.upgrade_hint()
        ));
        ctx.out.record("Build", Status::UpToDate, &gcc, package);
        return Ok(());
    }
    ctx.out.info(&format!("{package} is not installed."));
    ctx.out
        .phase(&format!("B) Installing {package} via {}", manager.name()));
    if ctx.dry_run() {
        ctx.out
            .act(&format!("would install {package} via {}", manager.name()));
        ctx.out.record("Build", Status::WouldInstall, "", package);
        return Ok(());
    }
    ctx.ensure_package_lists()?;
    manager.install(&ctx.programs, package, &ctx.out)?;
    ctx.programs.refresh_path(&ctx.platform);
    let gcc = gcc_version(&ctx.programs);
    ctx.out.ok(&format!("{package} installed (gcc {gcc})."));
    ctx.out.record("Build", Status::Installed, &gcc, package);
    Ok(())
}

fn gcc_version(programs: &Programs) -> String {
    programs
        .tool_version("gcc", &["--version"])
        .unwrap_or_else(|| "unknown".into())
}

fn run_windows(ctx: &mut Context) -> Result<()> {
    let winget = PackageManager::Winget;
    ctx.out
        .phase("A) Checking for the MSVC C++ build tools (vswhere)");
    if let Some(instance) = vswhere(&ctx.programs, &["-requires", VC_COMPONENT])
        .into_iter()
        .next()
    {
        let name = instance.display_name();
        let version = instance.version();
        ctx.out.ok(&format!(
            "{name} {version} has the C++ build tools ({}).",
            instance.path()
        ));
        if !(instance.product() == BUILD_TOOLS_PRODUCT
            && winget.is_installed(&ctx.programs, WINGET_ID))
        {
            ctx.out
                .info("Not winget-managed; the Visual Studio Installer keeps it updated.");
            ctx.out.record("Build", Status::UpToDate, &version, &name);
            return Ok(());
        }
        return update_build_tools(ctx, &version);
    }

    // Build Tools without the C++ workload: winget would see them as installed and do
    // nothing, so the workload is added through the Visual Studio Installer instead.
    if let Some(instance) = vswhere(&ctx.programs, &["-products", BUILD_TOOLS_PRODUCT])
        .into_iter()
        .next()
    {
        let path = instance.path();
        ctx.out.info(&format!(
            "{} is installed at {path} but lacks the C++ workload.",
            instance.display_name()
        ));
        ctx.out
            .phase("B) Adding the C++ workload (Visual Studio Installer)");
        if ctx.dry_run() {
            ctx.out.act(&format!("would add {VC_WORKLOAD} to {path}"));
            ctx.out.record(
                "Build",
                Status::WouldInstall,
                &instance.version(),
                "C++ workload",
            );
            return Ok(());
        }
        let setup = installer_dir().join("setup.exe");
        let setup = setup.to_string_lossy();
        let run = ctx.programs.run_logged(
            &ctx.out,
            &setup,
            &[
                "modify",
                "--installPath",
                &path,
                "--add",
                VC_WORKLOAD,
                "--includeRecommended",
                "--passive",
                "--norestart",
            ],
        )?;
        finish_install(ctx, run.code)?;
        return Ok(());
    }

    ctx.out
        .info("No Visual Studio with the C++ build tools was found.");
    ctx.out
        .phase("B) Installing Visual Studio Build Tools via winget (C++ workload)");
    let installer_args =
        format!("--wait --passive --norestart --add {VC_WORKLOAD} --includeRecommended");
    if ctx.dry_run() {
        ctx.out.act(&format!(
            "would run: winget install --id {WINGET_ID} --override \"{installer_args}\""
        ));
        ctx.out.record("Build", Status::WouldInstall, "", "");
        return Ok(());
    }
    ctx.out
        .info("This downloads a few GB and asks for administrator rights once.");
    winget.install_with_override(&ctx.programs, WINGET_ID, &installer_args, &ctx.out)?;
    finish_install(ctx, 0)
}

/// The Visual Studio Installer exits 3010 when a reboot completes the install.
fn finish_install(ctx: &mut Context, code: i32) -> Result<()> {
    const REBOOT_REQUIRED: i32 = 3010;
    if code != 0 && code != REBOOT_REQUIRED {
        bail!("the Visual Studio Installer exited with code {code}");
    }
    let Some(instance) = vswhere(&ctx.programs, &["-requires", VC_COMPONENT])
        .into_iter()
        .next()
    else {
        bail!("the install finished, but vswhere still finds no C++ build tools");
    };
    let version = instance.version();
    let note = if code == REBOOT_REQUIRED {
        "reboot to finish"
    } else {
        ""
    };
    ctx.out
        .ok(&format!("{} {version} installed.", instance.display_name()));
    if !note.is_empty() {
        ctx.out.warn("Reboot Windows to finish the install.");
    }
    ctx.out.record("Build", Status::Installed, &version, note);
    Ok(())
}

fn update_build_tools(ctx: &mut Context, current: &str) -> Result<()> {
    let winget = PackageManager::Winget;
    if ctx.args.skip_updates {
        ctx.out.skip("Update check suppressed by --skip-updates.");
        ctx.out.record("Build", Status::Skipped, current, "");
        return Ok(());
    }
    ctx.out.phase("B) Checking for a newer Build Tools release");
    if !winget.upgrade_available(&ctx.programs, WINGET_ID, &ctx.out) {
        ctx.out
            .ok(&format!("Build Tools are up to date ({current})."));
        ctx.out.record("Build", Status::UpToDate, current, "");
        return Ok(());
    }
    let latest = winget
        .available_version(&ctx.programs, WINGET_ID)
        .unwrap_or_else(|| "newer version".into());
    ctx.out
        .info(&format!("Update available: {current} -> {latest}"));
    ctx.out.phase("C) Updating Build Tools");
    if ctx.dry_run() {
        ctx.out
            .act(&format!("would run: winget upgrade --id {WINGET_ID}"));
        ctx.out.record(
            "Build",
            Status::WouldUpdate,
            current,
            &format!("-> {latest}"),
        );
        return Ok(());
    }
    winget.upgrade(&ctx.programs, WINGET_ID, &ctx.out)?;
    let new = vswhere(&ctx.programs, &["-requires", VC_COMPONENT])
        .into_iter()
        .next()
        .map(|instance| instance.version())
        .unwrap_or(latest);
    ctx.out
        .ok(&format!("Build Tools updated: {current} -> {new}"));
    ctx.out
        .record("Build", Status::Updated, &new, &format!("was {current}"));
    Ok(())
}

fn installer_dir() -> PathBuf {
    std::env::var_os("ProgramFiles(x86)")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\Program Files (x86)"))
        .join("Microsoft Visual Studio")
        .join("Installer")
}

/// Visual Studio instances (full IDE editions and Build Tools) matching `filter`, newest
/// first. vswhere ships with the Visual Studio Installer, so no installer means none.
fn vswhere(programs: &Programs, filter: &[&str]) -> Vec<VsInstance> {
    let vswhere = installer_dir().join("vswhere.exe");
    let mut args = vec!["-latest", "-format", "json", "-utf8"];
    if !filter.contains(&"-products") {
        args.extend(["-products", "*"]);
    }
    args.extend_from_slice(filter);
    let Some(run) = programs
        .capture(&vswhere.to_string_lossy(), &args)
        .filter(|run| run.success())
    else {
        return Vec::new();
    };
    match serde_json::from_str::<Value>(&run.stdout) {
        Ok(Value::Array(instances)) => instances.into_iter().map(VsInstance).collect(),
        _ => Vec::new(),
    }
}

/// One entry of vswhere's JSON output.
struct VsInstance(Value);

impl VsInstance {
    fn field(&self, key: &str) -> String {
        self.0[key].as_str().unwrap_or_default().to_string()
    }

    fn display_name(&self) -> String {
        Some(self.field("displayName"))
            .filter(|name| !name.is_empty())
            .unwrap_or_else(|| "Visual Studio".into())
    }

    fn version(&self) -> String {
        self.field("installationVersion")
    }

    fn path(&self) -> String {
        self.field("installationPath")
    }

    fn product(&self) -> String {
        self.field("productId")
    }
}
