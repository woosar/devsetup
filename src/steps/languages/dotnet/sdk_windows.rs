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
    ctx.phase("A) Checking whether the .NET SDK is installed");
    let all = installed_sdks(ctx);
    if all.is_empty() {
        ctx.info("No .NET SDK found.");
    } else {
        ctx.info(&format!(
            "Installed SDKs: {}",
            all.iter()
                .map(|(version, _)| version.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }
    let in_channel = channel_sdks(ctx, channel);

    if in_channel.is_empty() {
        ctx.phase(&format!("B) Installing .NET SDK {channel} via winget"));
        if ctx.dry_run() {
            ctx.act(&format!("would run: winget install --id {id}"));
            ctx.record(
                "DotNet",
                Status::WouldInstall,
                "",
                &format!("SDK {channel}"),
            );
            return Ok(());
        }
        ctx.install_package(&id)?;
        ctx.refresh_path();
        let version = newest(&channel_sdks(ctx, channel))
            .map_or_else(String::new, |(version, _)| version.to_string());
        ctx.ok(&format!("SDK {channel} installed ({version})."));
        ctx.record("DotNet", Status::Installed, &version, "");
        return Ok(());
    }

    let current = newest(&in_channel).map_or_else(String::new, |(version, _)| version.to_string());
    if ctx.args().skips_updates() {
        ctx.skip("Update check suppressed by --skip-updates.");
        ctx.record("DotNet", Status::Skipped, &current, "");
        return Ok(());
    }
    ctx.phase(&format!("B) Checking for a newer .NET SDK {channel}"));
    if !ctx.is_package_installed(&id) {
        ctx.warn(&format!(
            "SDK {channel} is present but not winget-managed (Visual Studio installs its own copy)."
        ));
        ctx.warn("Leaving it alone; update it through the Visual Studio Installer instead.");
        ctx.record("DotNet", Status::Skipped, &current, "not winget-managed");
        return Ok(());
    }
    if !ctx.has_package_upgrade(&id) {
        ctx.ok(&format!("SDK {channel} is up to date ({current})."));
        ctx.record("DotNet", Status::UpToDate, &current, "");
        return Ok(());
    }
    let latest = ctx
        .available_package_version(&id)
        .unwrap_or_else(|| "newer version".into());
    ctx.info(&format!("Update available -> {latest}"));
    ctx.phase("C) Updating the .NET SDK");
    if ctx.dry_run() {
        ctx.act(&format!("would run: winget upgrade --id {id}"));
        ctx.record(
            "DotNet",
            Status::WouldUpdate,
            &current,
            &format!("-> {latest}"),
        );
        return Ok(());
    }
    ctx.upgrade_package(&id)?;
    ctx.refresh_path();
    let new = newest(&channel_sdks(ctx, channel))
        .map_or_else(String::new, |(version, _)| version.to_string());
    ctx.ok(&format!("SDK updated: {current} -> {new}"));
    ctx.record("DotNet", Status::Updated, &new, &format!("was {current}"));
    Ok(())
}
