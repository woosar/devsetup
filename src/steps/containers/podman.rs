use anyhow::Result;

use crate::context::Context;
use crate::output::Status;
use crate::system::Version;

const WINGET_ID: &str = "RedHat.Podman";

pub fn label(_ctx: &Context) -> String {
    "Podman".into()
}

/// Podman. On Windows only the tool is installed; no podman machine is created or started.
///
/// Podman's own Windows installer and Podman Desktop often ship builds AHEAD of winget's
/// manifest, so a podman winget does not own is compared first and never downgraded.
pub fn run(ctx: &mut Context) -> Result<()> {
    if ctx.platform().is_linux() {
        return ctx.ensure_system_package("Podman", "podman", "podman", &["--version"]);
    }

    let foreign = ctx.find("podman").is_some() && !ctx.is_package_installed(WINGET_ID);
    if foreign && !ctx.args().skips_updates() {
        let installed = podman_version(ctx);
        let current = installed
            .as_ref()
            .map_or_else(|| "unknown".into(), Version::to_string);
        ctx.ok(&format!("Podman {current} found"));
        ctx.info("Not winget-managed (installed by Podman Desktop or the Podman installer).");
        let offered = ctx
            .capture(
                "winget",
                &[
                    "show",
                    "--id",
                    WINGET_ID,
                    "--exact",
                    "--disable-interactivity",
                    "--accept-source-agreements",
                ],
            )
            .and_then(|run| {
                run.stdout().lines().find_map(|line| {
                    line.trim()
                        .strip_prefix("Version:")
                        .map(|version| version.trim().to_string())
                })
            });
        match offered {
            None => {
                ctx.warn(
                    "Could not determine the winget version; leaving the existing install alone.",
                );
                ctx.record("Podman", Status::Skipped, &current, "not winget-managed");
            }
            Some(offered) if !is_older(installed.as_ref(), &offered) => {
                ctx.ok(&format!(
                    "Podman {current} is at or ahead of winget's {offered}. Leaving it alone."
                ));
                ctx.record(
                    "Podman",
                    Status::UpToDate,
                    &current,
                    &format!("winget has {offered}"),
                );
            }
            Some(offered) => {
                ctx.warn(&format!(
                    "winget offers {offered}, newer than the installed {current}."
                ));
                ctx.warn("Update through Podman Desktop, or reinstall via winget deliberately.");
                ctx.record(
                    "Podman",
                    Status::Skipped,
                    &current,
                    &format!("winget has {offered}"),
                );
            }
        }
        return Ok(());
    }
    ctx.ensure_system_package("Podman", WINGET_ID, "podman", &["--version"])
}

/// Whether the installed version is known to be older than what winget offers. If one of them
/// can't be read, it isn't.
#[must_use]
fn is_older(installed: Option<&Version>, offered: &str) -> bool {
    installed
        .zip(offered.parse::<Version>().ok())
        .is_some_and(|(installed, offered)| *installed < offered)
}

fn podman_version(ctx: &Context) -> Option<Version> {
    ctx.tool_version("podman", &["--version"])
}
