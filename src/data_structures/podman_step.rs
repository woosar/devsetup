use anyhow::Result;

use crate::context::Context;
use crate::data_structures::Step;
use crate::output::Status;
use crate::packages::PackageManager;
use crate::programs::Programs;
use crate::system::{self, Platform};

const WINGET_ID: &str = "RedHat.Podman";

/// Podman. On Windows only the tool is installed; no podman machine is created or started.
///
/// Podman's own Windows installer and Podman Desktop often ship builds AHEAD of winget's
/// manifest, so a podman winget does not own is compared first and never downgraded.
pub struct PodmanStep;

impl Step for PodmanStep {
    fn id(&self) -> &'static str {
        "podman"
    }

    fn label(&self, _ctx: &Context) -> String {
        "Podman".into()
    }

    fn supports(&self, _platform: &Platform) -> bool {
        true
    }

    fn run(&self, ctx: &mut Context) -> Result<()> {
        if ctx.platform.is_linux() {
            return ctx.ensure_system_package("Podman", "podman", "podman", &["--version"]);
        }

        let winget = PackageManager::Winget;
        let foreign =
            ctx.programs.find("podman").is_some() && !winget.is_installed(&ctx.programs, WINGET_ID);
        if foreign && !ctx.args.skip_updates {
            let current = podman_version(&ctx.programs).unwrap_or_else(|| "unknown".into());
            ctx.out.ok(&format!("Podman {current} found"));
            ctx.out
                .info("Not winget-managed (installed by Podman Desktop or the Podman installer).");
            let offered = ctx
                .programs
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
                    run.stdout.lines().find_map(|line| {
                        line.trim()
                            .strip_prefix("Version:")
                            .map(|version| version.trim().to_string())
                    })
                });
            match offered {
                None => {
                    ctx.out.warn("Could not determine the winget version; leaving the existing install alone.");
                    ctx.out
                        .record("Podman", Status::Skipped, &current, "not winget-managed");
                }
                Some(offered) if system::version_at_least(&current, &offered) != Some(false) => {
                    ctx.out.ok(&format!(
                        "Podman {current} is at or ahead of winget's {offered}. Leaving it alone."
                    ));
                    ctx.out.record(
                        "Podman",
                        Status::UpToDate,
                        &current,
                        &format!("winget has {offered}"),
                    );
                }
                Some(offered) => {
                    ctx.out.warn(&format!(
                        "winget offers {offered}, newer than the installed {current}."
                    ));
                    ctx.out.warn(
                        "Update through Podman Desktop, or reinstall via winget deliberately.",
                    );
                    ctx.out.record(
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
}

fn podman_version(programs: &Programs) -> Option<String> {
    programs.tool_version("podman", &["--version"])
}
