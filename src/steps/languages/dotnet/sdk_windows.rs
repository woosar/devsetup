use anyhow::Result;

use crate::context::Context;
use crate::output::Status;
use crate::steps::languages::dotnet::channel::Channel;
use crate::steps::languages::dotnet::sdk::{channel_sdks, installed_sdks, newest};

pub fn sdk_windows(ctx: &mut Context, channel: &Channel) -> Result<()> {
    // Previews and RCs ship as one rolling winget package until GA.
    let id = if channel.is_preview() {
        "Microsoft.DotNet.SDK.Preview".to_string()
    } else {
        format!("Microsoft.DotNet.SDK.{}", channel.major())
    };
    ctx.out
        .phase("A) Checking whether the .NET SDK is installed");
    let all = installed_sdks(&ctx.programs);
    if all.is_empty() {
        ctx.out.info("No .NET SDK found.");
    } else {
        ctx.out.info(&format!(
            "Installed SDKs: {}",
            all.iter()
                .map(|(version, _)| version.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }
    let in_channel = channel_sdks(&ctx.programs, channel);

    if in_channel.is_empty() {
        ctx.out
            .phase(&format!("B) Installing .NET SDK {channel} via winget"));
        if ctx.dry_run() {
            ctx.out.act(&format!("would run: winget install --id {id}"));
            ctx.out.record(
                "DotNet",
                Status::WouldInstall,
                "",
                &format!("SDK {channel}"),
            );
            return Ok(());
        }
        ctx.packages.install(&ctx.programs, &id, &ctx.out)?;
        ctx.programs.refresh_path(&ctx.platform);
        let version = newest(&channel_sdks(&ctx.programs, channel))
            .map_or_else(String::new, |(version, _)| version.to_string());
        ctx.out.ok(&format!("SDK {channel} installed ({version})."));
        ctx.out.record("DotNet", Status::Installed, &version, "");
        return Ok(());
    }

    let current = newest(&in_channel).map_or_else(String::new, |(version, _)| version.to_string());
    if ctx.args.skips_updates() {
        ctx.out.skip("Update check suppressed by --skip-updates.");
        ctx.out.record("DotNet", Status::Skipped, &current, "");
        return Ok(());
    }
    ctx.out
        .phase(&format!("B) Checking for a newer .NET SDK {channel}"));
    if !ctx.packages.is_installed(&ctx.programs, &id) {
        ctx.out.warn(&format!(
            "SDK {channel} is present but not winget-managed (Visual Studio installs its own copy)."
        ));
        ctx.out
            .warn("Leaving it alone; update it through the Visual Studio Installer instead.");
        ctx.out
            .record("DotNet", Status::Skipped, &current, "not winget-managed");
        return Ok(());
    }
    if !ctx.packages.upgrade_available(&ctx.programs, &id, &ctx.out) {
        ctx.out
            .ok(&format!("SDK {channel} is up to date ({current})."));
        ctx.out.record("DotNet", Status::UpToDate, &current, "");
        return Ok(());
    }
    let latest = ctx
        .packages
        .available_version(&ctx.programs, &id)
        .unwrap_or_else(|| "newer version".into());
    ctx.out.info(&format!("Update available -> {latest}"));
    ctx.out.phase("C) Updating the .NET SDK");
    if ctx.dry_run() {
        ctx.out.act(&format!("would run: winget upgrade --id {id}"));
        ctx.out.record(
            "DotNet",
            Status::WouldUpdate,
            &current,
            &format!("-> {latest}"),
        );
        return Ok(());
    }
    ctx.packages.upgrade(&ctx.programs, &id, &ctx.out)?;
    ctx.programs.refresh_path(&ctx.platform);
    let new = newest(&channel_sdks(&ctx.programs, channel))
        .map_or_else(String::new, |(version, _)| version.to_string());
    ctx.out.ok(&format!("SDK updated: {current} -> {new}"));
    ctx.out
        .record("DotNet", Status::Updated, &new, &format!("was {current}"));
    Ok(())
}
