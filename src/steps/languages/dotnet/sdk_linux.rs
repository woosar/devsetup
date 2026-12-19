use anyhow::{Context as _, Result, bail};

use crate::context::Context;
use crate::output::Status;
use crate::steps::languages::dotnet::channel::Channel;
use crate::steps::languages::dotnet::sdk::{channel_sdks, newest};
use crate::system::{self, Version};

pub fn sdk_linux(ctx: &mut Context, channel: &Channel) -> Result<()> {
    let user_dir = ctx.platform.home.join(".dotnet");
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
        ctx.out
            .info(&format!("No {}.x SDK present.", channel.major()));
        ctx.out.phase(&format!(
            "B) Installing .NET SDK {channel} into {}",
            user_dir.display()
        ));
        let args = install_args(ctx, channel, latest.as_ref().ok());
        if ctx.dry_run() {
            ctx.out
                .act(&format!("would run: dotnet-install.sh {}", args.join(" ")));
            ctx.out.record(
                "DotNet",
                Status::WouldInstall,
                "",
                &format!("SDK {channel}"),
            );
            return Ok(());
        }
        run_dotnet_install(ctx, &args)?;
        adopt_user_dotnet(ctx);
        let version = newest(&channel_sdks(&ctx.programs, channel))
            .map_or_else(String::new, |(version, _)| version.to_string());
        ctx.out.ok(&format!("SDK {channel} installed ({version})."));
        ctx.out.record(
            "DotNet",
            Status::Installed,
            &version,
            &user_dir.display().to_string(),
        );
        return Ok(());
    };

    ctx.out
        .ok(&format!("SDK {current} found at {}", location.display()));
    if ctx.args.skip_updates {
        ctx.out.skip("Update check suppressed by --skip-updates.");
        ctx.out
            .record("DotNet", Status::Skipped, current.as_str(), "");
        return Ok(());
    }
    ctx.out
        .phase(&format!("B) Checking for a newer .NET SDK {channel}"));
    let Ok(latest) = latest else {
        ctx.out.record(
            "DotNet",
            Status::Skipped,
            current.as_str(),
            "release metadata unreachable",
        );
        return Ok(());
    };
    if latest <= current {
        ctx.out
            .ok(&format!("SDK {channel} is up to date ({current})."));
        ctx.out
            .record("DotNet", Status::UpToDate, current.as_str(), "");
        return Ok(());
    }
    ctx.out
        .info(&format!("Update available: {current} -> {latest}"));
    if !location.starts_with(&user_dir) {
        let hint = ctx.packages.manager().upgrade_hint();
        ctx.out.warn(&format!(
            "This SDK belongs to the system package manager; update it with: {hint}"
        ));
        ctx.out.record(
            "DotNet",
            Status::Skipped,
            current.as_str(),
            &format!("-> {latest} via system packages"),
        );
        return Ok(());
    }
    ctx.out.phase("C) Updating the .NET SDK");
    let args = install_args(ctx, channel, Some(&latest));
    if ctx.dry_run() {
        ctx.out
            .act(&format!("would run: dotnet-install.sh {}", args.join(" ")));
        ctx.out.record(
            "DotNet",
            Status::WouldUpdate,
            current.as_str(),
            &format!("-> {latest}"),
        );
        return Ok(());
    }
    run_dotnet_install(ctx, &args)?;
    let new = newest(&channel_sdks(&ctx.programs, channel))
        .map_or_else(String::new, |(version, _)| version.to_string());
    ctx.out.ok(&format!("SDK updated: {current} -> {new}"));
    ctx.out
        .record("DotNet", Status::Updated, &new, &format!("was {current}"));
    Ok(())
}

/// Puts `~/.dotnet` first and sets DOTNET_ROOT, so this run uses the user-local SDK and
/// global tools find their runtime.
fn adopt_user_dotnet(ctx: &mut Context) {
    let user_dir = ctx.platform.home.join(".dotnet");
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
        ctx.platform
            .home
            .join(".dotnet")
            .to_string_lossy()
            .into_owned(),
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
        bail!("dotnet-install.sh failed with exit code {}", run.code);
    }
    Ok(())
}
