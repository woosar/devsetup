use anyhow::Result;

use crate::context::Context;
use crate::step::Step;
use crate::steps::languages::dotnet::aspire::aspire;
use crate::steps::languages::dotnet::channel::resolve_channel;
use crate::steps::languages::dotnet::sdk_linux::sdk_linux;
use crate::steps::languages::dotnet::sdk_windows::sdk_windows;

pub fn label(ctx: &Context) -> String {
    let track = if ctx.args.prerelease(Step::DotNet.id()) {
        "preview/RC"
    } else {
        "stable"
    };
    format!(
        ".NET SDK {} ({track}) + Aspire tooling",
        ctx.args.dotnet_channel
    )
}

/// The .NET SDK of one major channel, plus the Aspire CLI and project templates on top.
///
/// `--dotnet-channel latest` picks the newest GA major, or with `--prerelease dotnet` the
/// newest major including previews and release candidates; Aspire then follows its
/// prereleases too.
///
/// Windows uses winget (`Microsoft.DotNet.SDK.<major>`, or `Microsoft.DotNet.SDK.Preview`
/// while the channel is in preview). Linux installs into `~/.dotnet` with Microsoft's
/// `dotnet-install.sh`, which behaves the same on every distro; a distro SDK that already
/// provides the channel is left to the system package manager.
pub fn run(ctx: &mut Context) -> Result<()> {
    let prerelease = ctx.args.prerelease(Step::DotNet.id());
    let channel = resolve_channel(ctx, prerelease)?;
    ctx.out.info(&format!(
        "Channel '{}' resolves to .NET {channel}.",
        ctx.args.dotnet_channel
    ));
    if ctx.platform.is_windows() {
        sdk_windows(ctx, &channel)?;
    } else {
        sdk_linux(ctx, &channel)?;
    }
    if ctx.args.no_aspire {
        ctx.out.skip("Aspire tooling skipped by --no-aspire.");
        return Ok(());
    }
    aspire(ctx, prerelease)
}
