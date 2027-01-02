use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context as _, Result};
use serde_json::Value;

use crate::context::Context;
use crate::output::Status;
use crate::system::{self, Version};

const TOOL: &str = "Tauri CLI";
const PROGRAM: &str = "cargo-tauri";

/// What a Tauri app needs to build and run on Linux, from
/// <https://v2.tauri.app/start/prerequisites/>.
const APT_PACKAGES: &[&str] = &[
    "libwebkit2gtk-4.1-dev",
    "build-essential",
    "curl",
    "wget",
    "file",
    "libxdo-dev",
    "libssl-dev",
    "libayatana-appindicator3-dev",
    "librsvg2-dev",
];
const PACMAN_PACKAGES: &[&str] = &[
    "webkit2gtk-4.1",
    "base-devel",
    "curl",
    "wget",
    "file",
    "openssl",
    "appmenu-gtk-module",
    "libappindicator-gtk3",
    "librsvg",
    "xdotool",
];

/// Who takes care of an installed CLI.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Owner {
    /// It is in cargo's folder, where this step and `cargo install` put it.
    Devsetup,
    PackageManager,
    Unknown,
}

pub fn label(ctx: &Context) -> String {
    if ctx.platform().is_linux() {
        "Tauri CLI (+ system libraries)".into()
    } else {
        "Tauri CLI".into()
    }
}

/// The Tauri CLI (`cargo tauri`) as the ready-made program of Tauri's own release, because
/// `cargo install` would compile it for minutes. On Linux also the libraries that Tauri apps
/// are built with.
pub fn run(ctx: &mut Context) -> Result<()> {
    ctx.ensure_prerequisites("Tauri", APT_PACKAGES, PACMAN_PACKAGES)?;

    ctx.phase("A) Checking whether the Tauri CLI is installed");
    let Some(location) = ctx.find(PROGRAM) else {
        ctx.info(&format!("{PROGRAM} was not found on PATH."));
        let latest = latest_version(ctx)?;
        ctx.phase(&format!("B) Installing the Tauri CLI {latest}"));
        return install(ctx, None, &latest);
    };
    let current = cli_version(ctx);
    let shown = current.as_ref().map_or("", Version::as_str).to_string();
    ctx.ok(&format!("{TOOL} {shown} found at {}", location.display()));
    match owner(ctx, &location) {
        Owner::Devsetup => update(ctx, current.as_ref()),
        Owner::PackageManager => ctx.ensure_system_package(TOOL, PROGRAM, PROGRAM, &["--version"]),
        Owner::Unknown => {
            ctx.info("It was not installed by devsetup or cargo; leaving it alone.");
            ctx.record(TOOL, Status::Skipped, &shown, "installed by something else");
            Ok(())
        }
    }
}

fn update(ctx: &mut Context, current: Option<&Version>) -> Result<()> {
    let shown = current.map_or("", Version::as_str);
    if ctx.args().skips_updates() {
        ctx.skip("Update check suppressed by --skip-updates.");
        ctx.record(TOOL, Status::Skipped, shown, "");
        return Ok(());
    }
    ctx.phase("B) Checking for a newer Tauri CLI release");
    let latest = latest_version(ctx)?;
    if current == Some(&latest) && !ctx.args().forces_downloads() {
        ctx.ok(&format!("{TOOL} is up to date ({latest})."));
        ctx.record(TOOL, Status::UpToDate, shown, "");
        return Ok(());
    }
    ctx.phase(&format!("C) Updating the Tauri CLI to {latest}"));
    install(ctx, current, &latest)
}

/// Puts the released program into cargo's folder, over an older one.
fn install(ctx: &mut Context, current: Option<&Version>, latest: &Version) -> Result<()> {
    let destination = cargo_bin(ctx).join(file_name(ctx));
    let before = current.map_or("", Version::as_str);
    let is_update = destination.is_file();
    if ctx.dry_run() {
        ctx.act(&format!(
            "would install {TOOL} {latest} -> {}",
            destination.display()
        ));
        let status = if is_update {
            Status::WouldUpdate
        } else {
            Status::WouldInstall
        };
        ctx.record(TOOL, status, before, &format!("-> {latest}"));
        return Ok(());
    }
    download(ctx, latest, &destination)?;
    ctx.refresh_path();
    ctx.ok(&format!(
        "{TOOL} {latest} ready at {}",
        destination.display()
    ));
    if is_update {
        let detail = if before.is_empty() {
            String::new()
        } else {
            format!("was {before}")
        };
        ctx.record(TOOL, Status::Updated, latest.as_str(), &detail);
    } else {
        ctx.record(TOOL, Status::Installed, latest.as_str(), "");
    }
    Ok(())
}

fn download(ctx: &Context, version: &Version, destination: &Path) -> Result<()> {
    let tag = format!("tauri-cli-v{version}");
    let asset = asset_name(ctx);
    let release = ctx.http_json(&format!(
        "https://api.github.com/repos/tauri-apps/tauri/releases/tags/{tag}"
    ))?;
    let dir = system::scratch_dir("tauri")?;
    let archive = dir.path().join(&asset);
    ctx.download(
        &format!("https://github.com/tauri-apps/tauri/releases/download/{tag}/{asset}"),
        &archive,
    )?;
    match published_sha256(&release, &asset) {
        Some(expected) => system::verify_sha256(&archive, &expected)?,
        None => ctx.warn(&format!("GitHub lists no checksum for {asset}.")),
    }
    let name = file_name(ctx);
    let program = dir.path().join(name);
    if ctx.platform().is_windows() {
        let count = system::extract_zip(&archive, dir.path(), |entry| {
            (entry == name).then(|| PathBuf::from(name))
        })?;
        anyhow::ensure!(count == 1, "'{name}' not found in {asset}");
    } else {
        system::extract_tar_gz_entry(&archive, name, &program)?;
    }
    system::install_executable(&program, destination)
}

/// The newest stable release. GitHub's "latest" release doesn't help, because Tauri's
/// repository releases many crates.
fn latest_version(ctx: &Context) -> Result<Version> {
    let answer = ctx.http_json("https://crates.io/api/v1/crates/tauri-cli")?;
    answer["crate"]["max_stable_version"]
        .as_str()
        .and_then(Version::full)
        .context("crates.io names no stable tauri-cli release")
}

/// The SHA-256 that GitHub computed for a release file.
#[must_use]
fn published_sha256(release: &Value, asset: &str) -> Option<String> {
    release["assets"]
        .as_array()?
        .iter()
        .find(|entry| entry["name"] == asset)?["digest"]
        .as_str()?
        .strip_prefix("sha256:")
        .map(str::to_string)
}

fn cli_version(ctx: &Context) -> Option<Version> {
    ctx.tool_version(PROGRAM, &["--version"])
}

fn owner(ctx: &Context, location: &Path) -> Owner {
    let is_in_cargo_bin = location
        .parent()
        .is_some_and(|dir| is_same_dir(dir, &cargo_bin(ctx)));
    if is_in_cargo_bin {
        Owner::Devsetup
    } else if ctx.platform().is_linux() && system::system_owned(location) {
        Owner::PackageManager
    } else {
        Owner::Unknown
    }
}

/// Compares what the paths lead to, since Windows may spell the same folder differently.
fn is_same_dir(left: &Path, right: &Path) -> bool {
    match (fs::canonicalize(left), fs::canonicalize(right)) {
        (Ok(left), Ok(right)) => left == right,
        (Err(_), _) | (_, Err(_)) => false,
    }
}

/// On PATH through the rust step.
fn cargo_bin(ctx: &Context) -> PathBuf {
    ctx.home().join(".cargo").join("bin")
}

fn file_name(ctx: &Context) -> &'static str {
    if ctx.platform().is_windows() {
        "cargo-tauri.exe"
    } else {
        PROGRAM
    }
}

fn asset_name(ctx: &Context) -> String {
    let arch = ctx.platform().arch().rust_name();
    if ctx.platform().is_windows() {
        format!("{PROGRAM}-{arch}-pc-windows-msvc.zip")
    } else {
        format!("{PROGRAM}-{arch}-unknown-linux-gnu.tgz")
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn the_checksum_is_the_one_of_the_same_file() {
        let release = json!({ "assets": [
            { "name": "a.zip", "digest": "sha256:aa" },
            { "name": "b.tgz", "digest": "sha256:bb" },
            { "name": "old.tgz", "digest": null },
        ]});
        assert_eq!(published_sha256(&release, "b.tgz"), Some("bb".into()));
        assert_eq!(published_sha256(&release, "old.tgz"), None);
        assert_eq!(published_sha256(&release, "c.tgz"), None);
    }

    #[test]
    fn a_folder_is_the_same_however_it_is_spelled() {
        let dir = system::scratch_dir("tauri-test").unwrap();
        let bin = dir.path().join("bin");
        fs::create_dir(&bin).unwrap();
        assert!(is_same_dir(&bin, &dir.path().join("bin/../bin")));
        assert!(!is_same_dir(&bin, dir.path()));
        assert!(!is_same_dir(&bin, &dir.path().join("missing")));
    }
}
