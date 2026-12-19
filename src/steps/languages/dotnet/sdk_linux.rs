use std::path::PathBuf;

use anyhow::{Context as _, Result, bail};

use crate::context::Context;
use crate::output::Status;
use crate::steps::languages::dotnet::channel::Channel;
use crate::steps::languages::dotnet::sdk::{channel_sdks, newest};
use crate::system::{self, Version};

/// What can be done about an installed SDK.
#[derive(Debug, Clone, PartialEq, Eq)]
enum SdkState {
    /// The release metadata could not be read.
    Unknown,
    UpToDate,
    Outdated {
        latest: Version,
        owner: SdkOwner,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SdkOwner {
    /// Installed into the home directory by `dotnet-install.sh`.
    User,
    SystemPackages,
}

impl SdkState {
    #[must_use]
    fn new(current: &Version, latest: Option<Version>, owner: SdkOwner) -> Self {
        match latest {
            None => Self::Unknown,
            Some(latest) if latest <= *current => Self::UpToDate,
            Some(latest) => Self::Outdated { latest, owner },
        }
    }
}

pub fn sdk_linux(ctx: &mut Context, channel: &Channel) -> Result<()> {
    // .NET aborts at start-up without ICU, which minimal systems lack.
    ctx.ensure_prerequisites(".NET", &["libicu-dev"], &["icu"])?;
    adopt_user_dotnet(ctx);

    ctx.out
        .phase("A) Checking whether the .NET SDK is installed");
    let in_channel = channel_sdks(&ctx.programs, channel);
    let latest = latest_sdk(ctx, channel);
    match &latest {
        Ok(version) => ctx
            .out
            .info(&format!("Newest .NET {channel} SDK: {version}")),
        Err(err) => ctx.out.warn(&format!(
            "Could not read the .NET release metadata: {err:#}"
        )),
    }
    let Some((current, location)) = newest(&in_channel) else {
        return install(ctx, channel, latest.ok().as_ref());
    };
    ctx.out
        .ok(&format!("SDK {current} found at {}", location.display()));
    if ctx.args.skips_updates() {
        ctx.out.skip("Update check suppressed by --skip-updates.");
        ctx.out
            .record("DotNet", Status::Skipped, current.as_str(), "");
        return Ok(());
    }

    ctx.out
        .phase(&format!("B) Checking for a newer .NET SDK {channel}"));
    let owner = if location.starts_with(user_dir(ctx)) {
        SdkOwner::User
    } else {
        SdkOwner::SystemPackages
    };
    match SdkState::new(&current, latest.ok(), owner) {
        SdkState::Unknown => {
            ctx.out.record(
                "DotNet",
                Status::Skipped,
                current.as_str(),
                "release metadata unreachable",
            );
            Ok(())
        }
        SdkState::UpToDate => {
            ctx.out
                .ok(&format!("SDK {channel} is up to date ({current})."));
            ctx.out
                .record("DotNet", Status::UpToDate, current.as_str(), "");
            Ok(())
        }
        SdkState::Outdated { latest, owner } => {
            ctx.out
                .info(&format!("Update available: {current} -> {latest}"));
            match owner {
                SdkOwner::User => update(ctx, channel, &current, &latest),
                SdkOwner::SystemPackages => {
                    leave_to_system(ctx, &current, &latest);
                    Ok(())
                }
            }
        }
    }
}

fn user_dir(ctx: &Context) -> PathBuf {
    ctx.platform.home().join(".dotnet")
}

fn install(ctx: &mut Context, channel: &Channel, latest: Option<&Version>) -> Result<()> {
    let user_dir = user_dir(ctx).display().to_string();
    ctx.out
        .info(&format!("No {}.x SDK present.", channel.major()));
    ctx.out
        .phase(&format!("B) Installing .NET SDK {channel} into {user_dir}"));
    let args = install_args(ctx, channel, latest);
    if ctx.dry_run() {
        ctx.out
            .act(&format!("would run: dotnet-install.sh {}", args.join(" ")));
        let detail = format!("SDK {channel}");
        ctx.out.record("DotNet", Status::WouldInstall, "", &detail);
        return Ok(());
    }
    run_dotnet_install(ctx, &args)?;
    adopt_user_dotnet(ctx);
    let version = newest_version(ctx, channel);
    ctx.out.ok(&format!("SDK {channel} installed ({version})."));
    ctx.out
        .record("DotNet", Status::Installed, &version, &user_dir);
    Ok(())
}

fn leave_to_system(ctx: &mut Context, current: &Version, latest: &Version) {
    let hint = ctx.packages.manager().upgrade_hint();
    ctx.out.warn(&format!(
        "This SDK belongs to the system package manager; update it with: {hint}"
    ));
    let detail = format!("-> {latest} via system packages");
    ctx.out
        .record("DotNet", Status::Skipped, current.as_str(), &detail);
}

fn update(ctx: &mut Context, channel: &Channel, current: &Version, latest: &Version) -> Result<()> {
    ctx.out.phase("C) Updating the .NET SDK");
    let args = install_args(ctx, channel, Some(latest));
    if ctx.dry_run() {
        ctx.out
            .act(&format!("would run: dotnet-install.sh {}", args.join(" ")));
        let detail = format!("-> {latest}");
        ctx.out
            .record("DotNet", Status::WouldUpdate, current.as_str(), &detail);
        return Ok(());
    }
    run_dotnet_install(ctx, &args)?;
    let new = newest_version(ctx, channel);
    ctx.out.ok(&format!("SDK updated: {current} -> {new}"));
    ctx.out
        .record("DotNet", Status::Updated, &new, &format!("was {current}"));
    Ok(())
}

/// The newest installed SDK of the channel, as text for the output.
fn newest_version(ctx: &Context, channel: &Channel) -> String {
    newest(&channel_sdks(&ctx.programs, channel))
        .map_or_else(String::new, |(version, _)| version.to_string())
}

/// Puts `~/.dotnet` first and sets DOTNET_ROOT, so this run uses the user-local SDK and
/// global tools find their runtime.
fn adopt_user_dotnet(ctx: &mut Context) {
    let user_dir = user_dir(ctx);
    if user_dir.join("dotnet").is_file() {
        ctx.programs
            .set_env("DOTNET_ROOT", &user_dir.to_string_lossy());
        ctx.programs.refresh_path(&ctx.platform);
    }
}

fn latest_sdk(ctx: &Context, channel: &Channel) -> Result<Version> {
    let url = format!(
        "https://builds.dotnet.microsoft.com/dotnet/release-metadata/{}.0/releases.json",
        channel.major()
    );
    let metadata = ctx.http_json(&url)?;
    let latest = metadata["latest-sdk"]
        .as_str()
        .context("release metadata has no latest-sdk")?;
    Ok(latest.parse()?)
}

/// `dotnet-install.sh` arguments: the exact version when the metadata named one, otherwise
/// the channel (whose default quality is GA, so a preview channel needs `--quality preview`).
fn install_args(ctx: &Context, channel: &Channel, version: Option<&Version>) -> Vec<String> {
    let mut args: Vec<String> = match version {
        Some(version) => vec!["--version".into(), version.to_string()],
        None => vec!["--channel".into(), format!("{}.0", channel.major())],
    };
    if version.is_none() && channel.is_preview() {
        args.extend(["--quality".into(), "preview".into()]);
    }
    args.extend([
        "--install-dir".into(),
        user_dir(ctx).to_string_lossy().into_owned(),
    ]);
    args
}

fn run_dotnet_install(ctx: &Context, args: &[String]) -> Result<()> {
    let dir = system::scratch_dir("dotnet")?;
    let script = dir.path().join("dotnet-install.sh");
    ctx.download("https://dot.net/v1/dotnet-install.sh", &script)?;
    let script = script.to_string_lossy().into_owned();
    let argv: Vec<&str> = std::iter::once(script.as_str())
        .chain(args.iter().map(String::as_str))
        .collect();
    let run = ctx.programs.run_attached("bash", &argv)?;
    if !run.success() {
        bail!("dotnet-install.sh failed with exit code {}", run.code());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_newer_sdk_makes_the_installed_one_outdated() {
        let version = |text: &str| text.parse::<Version>().unwrap();
        let current = version("11.0.100-rc.2.25502.107");
        let state = |latest| SdkState::new(&current, latest, SdkOwner::User);
        assert_eq!(state(None), SdkState::Unknown);
        assert_eq!(
            state(Some(version("11.0.100-rc.1.25451.107"))),
            SdkState::UpToDate
        );
        assert_eq!(
            state(Some(version("11.0.100"))),
            SdkState::Outdated {
                latest: version("11.0.100"),
                owner: SdkOwner::User
            }
        );
    }
}
