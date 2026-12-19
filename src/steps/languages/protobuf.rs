use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Result, bail};

use crate::context::Context;
use crate::output::Status;
use crate::programs::Programs;
use crate::step::Step;
use crate::system::{self, Version};

const WINGET_ID: &str = "Google.Protobuf";

pub fn label(ctx: &Context) -> String {
    format!("Protobuf (protoc, minimum {})", ctx.args.min_protoc)
}

/// protoc, with a hard minimum version (`--min-protoc`): gRPC toolchains break silently
/// against an old protoc, so being below it fails the step.
///
/// Windows uses winget. Linux installs the official release zip into `~/.local`, because
/// distro packages (apt especially) lag far behind the minimum. Only that zip has release
/// candidates (`--prerelease protobuf`); winget carries stable builds only.
///
/// Every run also makes sure new terminals find protoc: on Windows its folder goes into the
/// user PATH (winget does not always register its Links folder, e.g. on managed machines);
/// on Linux the shell-env step puts `~/.local/bin` first on PATH.
pub fn run(ctx: &mut Context) -> Result<()> {
    if ctx.platform.is_windows() {
        run_windows(ctx)?;
        persist_windows_path(ctx)
    } else {
        run_linux(ctx)?;
        if ctx.args.no_config && !ctx.dry_run() {
            ctx.out.warn("--no-config leaves the shell files alone; make sure ~/.local/bin is on PATH (first) for protoc.");
        }
        Ok(())
    }
}

/// Windows: puts the folder of the installed protoc into the user PATH unless the registry
/// PATH already has it. Nothing to do when there is no protoc (e.g. a dry run before install).
fn persist_windows_path(ctx: &mut Context) -> Result<()> {
    ctx.programs.refresh_path(&ctx.platform);
    let Some(dir) = windows_protoc(&ctx.programs)
        .as_deref()
        .and_then(Path::parent)
        .map(Path::to_path_buf)
    else {
        return Ok(());
    };
    if let Err(error) = ctx.ensure_user_path(&dir) {
        ctx.out.fail(&format!(
            "protoc is installed in {} but could not be added to PATH: {error:#}",
            dir.display()
        ));
        ctx.out.record(
            "Protobuf PATH",
            Status::Failed,
            "",
            &dir.display().to_string(),
        );
    }
    Ok(())
}

/// The protoc a new terminal should run: the one on the search PATH, else where winget puts
/// it -- the Links folder of a portable install, or the package folder itself.
fn windows_protoc(programs: &Programs) -> Option<PathBuf> {
    if let Some(found) = programs.find("protoc") {
        return Some(found);
    }
    let roots: Vec<PathBuf> = [
        std::env::var_os("LOCALAPPDATA").map(|dir| PathBuf::from(dir).join(r"Microsoft\WinGet")),
        std::env::var_os("ProgramFiles").map(|dir| PathBuf::from(dir).join("WinGet")),
    ]
    .into_iter()
    .flatten()
    .collect();
    let links = roots.iter().map(|root| root.join(r"Links\protoc.exe"));
    let packages = roots.iter().flat_map(|root| {
        fs::read_dir(root.join("Packages"))
            .into_iter()
            .flatten()
            .flatten()
            .filter(|entry| {
                entry
                    .file_name()
                    .to_string_lossy()
                    .starts_with(&format!("{WINGET_ID}_"))
            })
            .map(|entry| entry.path().join(r"bin\protoc.exe"))
    });
    links.chain(packages).find(|path| path.is_file())
}

fn protoc_version(programs: &Programs) -> Option<Version> {
    programs.tool_version("protoc", &["--version"])
}

/// When the minimum version is checked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Moment {
    /// A protoc that is too old is only a warning, because the step is about to fix it.
    BeforeInstall,
    /// A protoc that is still too old is a failure.
    AfterInstall,
}

/// Reports whether `version` meets the minimum; `None` when it cannot be parsed.
fn check_minimum(ctx: &Context, version: Option<&Version>, moment: Moment) -> Option<bool> {
    let minimum = &ctx.args.min_protoc;
    let (Some(version), Ok(wanted)) = (version, minimum.parse::<Version>()) else {
        ctx.out.warn(&format!(
            "Could not parse protoc version '{}'; cannot verify the {minimum} minimum.",
            version.map_or("unknown", Version::as_str)
        ));
        return None;
    };
    if version.meets_minimum(&wanted) {
        if version.is_prerelease() {
            ctx.out.warn(&format!(
                "protoc {version} meets {minimum} but is a prerelease build."
            ));
        }
        ctx.out.ok(&format!(
            "protoc {version} satisfies the required minimum of {minimum}."
        ));
        Some(true)
    } else {
        let message = format!("protoc {version} is BELOW the required minimum of {minimum}.");
        match moment {
            Moment::BeforeInstall => ctx.out.warn(&message),
            Moment::AfterInstall => ctx.out.fail(&message),
        }
        Some(false)
    }
}

fn finish(ctx: &mut Context, before: Option<&str>) {
    if ctx.platform.is_windows() {
        // Before checking, so a portable install whose folder winget left off PATH still counts.
        let _ = persist_windows_path(ctx);
    }
    ctx.programs.refresh_path(&ctx.platform);
    let Some(new) = protoc_version(&ctx.programs) else {
        ctx.out.warn(
            "protobuf installed, but protoc is not yet visible on PATH. Open a new terminal.",
        );
        ctx.out.record(
            "Protobuf",
            Status::Installed,
            "",
            "restart terminal for PATH",
        );
        return;
    };
    if check_minimum(ctx, Some(&new), Moment::AfterInstall) == Some(false) {
        // Almost always an older copy that still comes first on PATH.
        let location = ctx
            .programs
            .find("protoc")
            .map(|path| path.display().to_string())
            .unwrap_or_default();
        ctx.out.fail(&format!(
            "protoc on PATH still does not meet the minimum. Check PATH order: {location}"
        ));
        ctx.out.record(
            "Protobuf",
            Status::Failed,
            new.as_str(),
            &format!("below min {}", ctx.args.min_protoc),
        );
        return;
    }
    match before {
        None => {
            ctx.out.ok(&format!("protoc {new} installed."));
            ctx.out
                .record("Protobuf", Status::Installed, new.as_str(), "");
        }
        Some(before) if new.is_tagged(before) => {
            ctx.out
                .record("Protobuf", Status::UpToDate, new.as_str(), "")
        }
        Some(before) => {
            ctx.out.ok(&format!("protoc updated: {before} -> {new}"));
            ctx.out.record(
                "Protobuf",
                Status::Updated,
                new.as_str(),
                &format!("was {before}"),
            );
        }
    }
}

fn run_windows(ctx: &mut Context) -> Result<()> {
    ctx.out.phase("A) Checking whether protoc is installed");
    let Some(location) = ctx.programs.find("protoc") else {
        ctx.out.info("protoc was not found on PATH.");
        ctx.out.phase("B) Installing protobuf via winget");
        if ctx.dry_run() {
            ctx.out
                .act(&format!("would run: winget install --id {WINGET_ID}"));
            ctx.out.record("Protobuf", Status::WouldInstall, "", "");
            return Ok(());
        }
        ctx.packages.install(&ctx.programs, WINGET_ID, &ctx.out)?;
        finish(ctx, None);
        return Ok(());
    };

    let installed = protoc_version(&ctx.programs);
    let current = installed
        .as_ref()
        .map_or_else(|| "unknown".into(), Version::to_string);
    ctx.out
        .ok(&format!("protoc {current} found at {}", location.display()));
    let meets = check_minimum(ctx, installed.as_ref(), Moment::BeforeInstall);
    let managed = ctx.packages.is_installed(&ctx.programs, WINGET_ID);
    if !managed {
        // A winget install would not replace a hand-placed protoc; PATH order picks the winner.
        ctx.out.warn(&format!(
            "This protoc is not winget-managed; it lives at {}.",
            location.display()
        ));
        if meets == Some(false) {
            ctx.out.warn("Installing the winget package will NOT remove it. Whichever appears first on PATH wins.");
        }
    }
    if ctx.args.skip_updates && meets != Some(false) {
        ctx.out.skip("Update check suppressed by --skip-updates.");
        ctx.out.record("Protobuf", Status::Skipped, &current, "");
        return Ok(());
    }

    ctx.out.phase("B) Checking for a newer protobuf release");
    let upgrade = managed
        && ctx
            .packages
            .upgrade_available(&ctx.programs, WINGET_ID, &ctx.out);
    if meets == Some(false) {
        ctx.out.info(&format!(
            "Action required: protoc must reach {}.",
            ctx.args.min_protoc
        ));
    } else if !upgrade {
        ctx.out.ok(&format!("protoc is up to date ({current})."));
        ctx.out.record("Protobuf", Status::UpToDate, &current, "");
        return Ok(());
    } else {
        let latest = ctx
            .packages
            .available_version(&ctx.programs, WINGET_ID)
            .unwrap_or_else(|| "newer version".into());
        ctx.out
            .info(&format!("Update available: {current} -> {latest}"));
    }

    ctx.out.phase("C) Updating protobuf");
    if ctx.dry_run() {
        let verb = if managed { "upgrade" } else { "install" };
        ctx.out
            .act(&format!("would run: winget {verb} --id {WINGET_ID}"));
        ctx.out.record(
            "Protobuf",
            Status::WouldUpdate,
            &current,
            &format!("min {}", ctx.args.min_protoc),
        );
        return Ok(());
    }
    if managed {
        ctx.packages.upgrade(&ctx.programs, WINGET_ID, &ctx.out)?
    } else {
        ctx.packages.install(&ctx.programs, WINGET_ID, &ctx.out)?
    }
    finish(ctx, Some(&current));
    Ok(())
}

fn run_linux(ctx: &mut Context) -> Result<()> {
    let local_bin = ctx.platform.home().join(".local/bin");
    ctx.out.phase("A) Checking whether protoc is installed");
    let found = ctx.programs.find("protoc");
    let current = found.as_ref().and_then(|_| protoc_version(&ctx.programs));
    if let (Some(location), Some(version)) = (&found, &current) {
        ctx.out
            .ok(&format!("protoc {version} found at {}", location.display()));
    } else {
        ctx.out.info("protoc was not found on PATH.");
    }
    let meets = current
        .as_ref()
        .and_then(|version| check_minimum(ctx, Some(version), Moment::BeforeInstall));

    if let (Some(location), Some(version)) = (&found, &current) {
        if ctx.args.skip_updates && meets != Some(false) {
            ctx.out.skip("Update check suppressed by --skip-updates.");
            ctx.out
                .record("Protobuf", Status::Skipped, version.as_str(), "");
            return Ok(());
        }
        if system::system_owned(location) && meets == Some(true) {
            ctx.out.info("This protoc is a system package and meets the minimum; the system upgrade keeps it current.");
            ctx.out.record(
                "Protobuf",
                Status::UpToDate,
                version.as_str(),
                "system package",
            );
            return Ok(());
        }
        if system::system_owned(location) {
            ctx.out.info(&format!("The system protoc is too old; installing a current one into {} (it comes first on PATH).", local_bin.display()));
        }
    }

    ctx.out.phase("B) Checking for the newest protobuf release");
    let release = ctx.github_release(
        "protocolbuffers/protobuf",
        ctx.args.prerelease(Step::Protobuf),
    )?;
    let tag = release["tag_name"].as_str().unwrap_or_default();
    let latest = tag.trim_start_matches('v').to_string();
    ctx.out.info(&format!("Newest release: {latest}"));
    if let (Some(location), Some(version)) = (&found, &current)
        && !system::system_owned(location)
        && version.is_tagged(&latest)
    {
        ctx.out.ok(&format!("protoc is up to date ({version})."));
        ctx.out
            .record("Protobuf", Status::UpToDate, version.as_str(), "");
        return Ok(());
    }

    ctx.out
        .phase(&format!("C) Installing protoc {latest} into ~/.local"));
    // Release candidates spell the version differently in asset names (v34.0-rc1 ships
    // protoc-34.0-rc-1-...), so pick the asset by its platform suffix.
    let suffix = format!("-linux-{}.zip", ctx.platform.arch().protoc_name());
    let asset = release["assets"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|asset| asset["name"].as_str())
        .find(|name| name.starts_with("protoc-") && name.ends_with(&suffix))
        .map(str::to_string)
        .unwrap_or_else(|| format!("protoc-{latest}{suffix}"));
    let url =
        format!("https://github.com/protocolbuffers/protobuf/releases/download/{tag}/{asset}");
    if ctx.dry_run() {
        ctx.out.act(&format!("would download {url}"));
        let status = if current.is_some() {
            Status::WouldUpdate
        } else {
            Status::WouldInstall
        };
        ctx.out.record(
            "Protobuf",
            status,
            current.as_ref().map_or("", Version::as_str),
            &format!("-> {latest}"),
        );
        return Ok(());
    }
    let dir = system::scratch_dir("protoc")?;
    let archive = dir.path().join(&asset);
    ctx.download(&url, &archive)?;
    let local = ctx.platform.home().join(".local");
    let extracted = system::extract_zip(&archive, &local, |name| {
        (name == "bin/protoc" || name.starts_with("include/")).then(|| PathBuf::from(name))
    })?;
    if extracted == 0 {
        bail!("{asset} contained no protoc binary");
    }
    system::make_executable(&local_bin.join("protoc"))?;
    ctx.out.ok(&format!(
        "installed protoc {latest} -> {}",
        local_bin.join("protoc").display()
    ));
    finish(ctx, current.as_ref().map(Version::as_str));
    Ok(())
}
