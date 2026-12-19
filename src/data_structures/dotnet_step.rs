use std::fmt;
use std::fs;
use std::path::PathBuf;

use anyhow::{Context as _, Result, bail};
use serde_json::Value;

use crate::context::Context;
use crate::data_structures::Step;
use crate::output::Status;
use crate::packages::PackageManager;
use crate::programs::Programs;
use crate::system::{self, Platform};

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
pub struct DotNetStep;

impl Step for DotNetStep {
    fn id(&self) -> &'static str {
        "dotnet"
    }

    fn label(&self, ctx: &Context) -> String {
        let track = if ctx.args.prerelease(self.id()) {
            "preview/RC"
        } else {
            "stable"
        };
        format!(
            ".NET SDK {} ({track}) + Aspire tooling",
            ctx.args.dotnet_channel
        )
    }

    fn supports(&self, _platform: &Platform) -> bool {
        true
    }

    fn offers_prerelease(&self, _platform: &Platform) -> bool {
        true
    }

    fn run(&self, ctx: &mut Context) -> Result<()> {
        let prerelease = ctx.args.prerelease(self.id());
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
}

const RELEASES_INDEX: &str =
    "https://builds.dotnet.microsoft.com/dotnet/release-metadata/releases-index.json";

/// One major .NET channel from the release index.
#[derive(Debug, Clone)]
struct Channel {
    major: String,
    /// Still in preview or release-candidate phase, not GA yet.
    preview: bool,
}

impl fmt::Display for Channel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.preview {
            write!(f, "{} (preview)", self.major)
        } else {
            write!(f, "{}", self.major)
        }
    }
}

/// Turns `--dotnet-channel` into a concrete major. An explicit major only consults the
/// index to learn whether it is still in preview, so it also works offline.
fn resolve_channel(ctx: &Context, prerelease: bool) -> Result<Channel> {
    let wanted = ctx.args.dotnet_channel.trim().to_lowercase();
    let index = ctx.http_json(RELEASES_INDEX);
    if wanted != "latest" {
        let major = wanted.trim_end_matches(".0").to_string();
        let preview = index.ok().is_some_and(|index| {
            channels(&index)
                .iter()
                .any(|channel| channel.major == major && channel.preview)
        });
        if preview && !prerelease {
            bail!(
                ".NET {major} has no stable release yet; add --prerelease dotnet to follow its previews"
            );
        }
        return Ok(Channel { major, preview });
    }
    let index =
        index.context("cannot read the .NET release index to resolve the 'latest' channel")?;
    channels(&index)
        .into_iter()
        .filter(|channel| prerelease || !channel.preview)
        .max_by_key(|channel| channel.major.parse::<u64>().unwrap_or_default())
        .context("the .NET release index lists no supported channel")
}

/// Every channel in the release index that is not end-of-life.
fn channels(index: &Value) -> Vec<Channel> {
    index["releases-index"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|entry| {
            let major = entry["channel-version"]
                .as_str()?
                .split('.')
                .next()?
                .to_string();
            match entry["support-phase"].as_str()? {
                "eol" => None,
                phase => Some(Channel {
                    major,
                    preview: matches!(phase, "preview" | "go-live"),
                }),
            }
        })
        .collect()
}

/// Installed SDK versions from `dotnet --list-sdks` (`10.0.100 [C:\Program Files\dotnet\sdk]`).
fn installed_sdks(programs: &Programs) -> Vec<(String, PathBuf)> {
    let Some(run) = programs.capture("dotnet", &["--list-sdks"]) else {
        return Vec::new();
    };
    run.stdout
        .lines()
        .filter_map(|line| {
            let (version, path) = line.trim().split_once(' ')?;
            Some((
                version.to_string(),
                PathBuf::from(path.trim().trim_start_matches('[').trim_end_matches(']')),
            ))
        })
        .collect()
}

fn channel_sdks(programs: &Programs, channel: &Channel) -> Vec<(String, PathBuf)> {
    let prefix = format!("{}.", channel.major);
    installed_sdks(programs)
        .into_iter()
        .filter(|(version, _)| version.starts_with(&prefix))
        .collect()
}

fn newest(sdks: &[(String, PathBuf)]) -> Option<(String, PathBuf)> {
    sdks.iter()
        .max_by_key(|(version, _)| system::release_order(version))
        .cloned()
}

fn sdk_windows(ctx: &mut Context, channel: &Channel) -> Result<()> {
    // Previews and RCs ship as one rolling winget package until GA.
    let id = if channel.preview {
        "Microsoft.DotNet.SDK.Preview".to_string()
    } else {
        format!("Microsoft.DotNet.SDK.{}", channel.major)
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
        PackageManager::Winget.install(&ctx.programs, &id, &ctx.out)?;
        ctx.programs.refresh_path(&ctx.platform);
        let version = newest(&channel_sdks(&ctx.programs, channel))
            .map(|(version, _)| version)
            .unwrap_or_default();
        ctx.out.ok(&format!("SDK {channel} installed ({version})."));
        ctx.out.record("DotNet", Status::Installed, &version, "");
        return Ok(());
    }

    let current = newest(&in_channel)
        .map(|(version, _)| version)
        .unwrap_or_default();
    if ctx.args.skip_updates {
        ctx.out.skip("Update check suppressed by --skip-updates.");
        ctx.out.record("DotNet", Status::Skipped, &current, "");
        return Ok(());
    }
    ctx.out
        .phase(&format!("B) Checking for a newer .NET SDK {channel}"));
    if !PackageManager::Winget.is_installed(&ctx.programs, &id) {
        ctx.out.warn(&format!(
            "SDK {channel} is present but not winget-managed (Visual Studio installs its own copy)."
        ));
        ctx.out
            .warn("Leaving it alone; update it through the Visual Studio Installer instead.");
        ctx.out
            .record("DotNet", Status::Skipped, &current, "not winget-managed");
        return Ok(());
    }
    if !PackageManager::Winget.upgrade_available(&ctx.programs, &id, &ctx.out) {
        ctx.out
            .ok(&format!("SDK {channel} is up to date ({current})."));
        ctx.out.record("DotNet", Status::UpToDate, &current, "");
        return Ok(());
    }
    let latest = PackageManager::Winget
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
    PackageManager::Winget.upgrade(&ctx.programs, &id, &ctx.out)?;
    ctx.programs.refresh_path(&ctx.platform);
    let new = newest(&channel_sdks(&ctx.programs, channel))
        .map(|(version, _)| version)
        .unwrap_or_default();
    ctx.out.ok(&format!("SDK updated: {current} -> {new}"));
    ctx.out
        .record("DotNet", Status::Updated, &new, &format!("was {current}"));
    Ok(())
}

fn sdk_linux(ctx: &mut Context, channel: &Channel) -> Result<()> {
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
            .info(&format!("No {}.x SDK present.", channel.major));
        ctx.out.phase(&format!(
            "B) Installing .NET SDK {channel} into {}",
            user_dir.display()
        ));
        let args = install_args(ctx, channel, latest.as_deref().ok());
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
            .map(|(version, _)| version)
            .unwrap_or_default();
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
        ctx.out.record("DotNet", Status::Skipped, &current, "");
        return Ok(());
    }
    ctx.out
        .phase(&format!("B) Checking for a newer .NET SDK {channel}"));
    let Ok(latest) = latest else {
        ctx.out.record(
            "DotNet",
            Status::Skipped,
            &current,
            "release metadata unreachable",
        );
        return Ok(());
    };
    if !system::newer_release(&latest, &current) {
        ctx.out
            .ok(&format!("SDK {channel} is up to date ({current})."));
        ctx.out.record("DotNet", Status::UpToDate, &current, "");
        return Ok(());
    }
    ctx.out
        .info(&format!("Update available: {current} -> {latest}"));
    if !location.starts_with(&user_dir) {
        let hint = ctx
            .package_manager
            .map(PackageManager::upgrade_hint)
            .unwrap_or_default();
        ctx.out.warn(&format!(
            "This SDK belongs to the system package manager; update it with: {hint}"
        ));
        ctx.out.record(
            "DotNet",
            Status::Skipped,
            &current,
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
            &current,
            &format!("-> {latest}"),
        );
        return Ok(());
    }
    run_dotnet_install(ctx, &args)?;
    let new = newest(&channel_sdks(&ctx.programs, channel))
        .map(|(version, _)| version)
        .unwrap_or_default();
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

fn latest_sdk(ctx: &Context, channel: &Channel) -> Result<String> {
    let url = format!(
        "https://builds.dotnet.microsoft.com/dotnet/release-metadata/{}.0/releases.json",
        channel.major
    );
    let metadata = ctx.http_json(&url)?;
    metadata["latest-sdk"]
        .as_str()
        .map(str::to_string)
        .context("release metadata has no latest-sdk")
}

/// `dotnet-install.sh` arguments: the exact version when the metadata named one, otherwise
/// the channel (whose default quality is GA, so a preview channel needs `--quality preview`).
fn install_args(ctx: &Context, channel: &Channel, version: Option<&str>) -> Vec<String> {
    let mut args: Vec<String> = match version {
        Some(version) => vec!["--version".into(), version.into()],
        None => vec!["--channel".into(), format!("{}.0", channel.major)],
    };
    if version.is_none() && channel.preview {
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
    let dir = system::temp_dir("dotnet")?;
    let script = dir.join("dotnet-install.sh");
    ctx.download("https://dot.net/v1/dotnet-install.sh", &script)?;
    let script = script.to_string_lossy().into_owned();
    let argv: Vec<&str> = std::iter::once(script.as_str())
        .chain(args.iter().map(String::as_str))
        .collect();
    let run = ctx.programs.run_attached("bash", &argv);
    let _ = fs::remove_dir_all(&dir);
    let run = run?;
    if !run.success() {
        bail!("dotnet-install.sh failed with exit code {}", run.code);
    }
    Ok(())
}

fn aspire_version(programs: &Programs) -> Option<String> {
    // `aspire --version` appends a build hash (13.4.6+87fe259e...); keep the semver.
    programs
        .capture("aspire", &["--version"])
        .and_then(|run| {
            run.stdout.lines().next().map(|line| {
                line.split('+')
                    .next()
                    .unwrap_or_default()
                    .trim()
                    .to_string()
            })
        })
        .filter(|version| !version.is_empty())
}

/// The newest Aspire.Cli on NuGet.
fn latest_aspire(ctx: &Context, prerelease: bool) -> Option<String> {
    latest_nuget(ctx, "aspire.cli", prerelease)
}

/// The version of an installed `dotnet new` template package, from `dotnet new uninstall`
/// (which only lists what is installed when called without arguments).
fn installed_template_version(programs: &Programs, package: &str) -> Option<String> {
    let run = programs.capture("dotnet", &["new", "uninstall"])?;
    let mut lines = run.stdout.lines().skip_while(|line| line.trim() != package);
    lines.next()?;
    lines.take(3).find_map(|line| {
        line.trim()
            .strip_prefix("Version:")
            .map(|version| version.trim().to_string())
    })
}

/// The newest version of a NuGet package (`id` in lower case); prereleases only on request.
fn latest_nuget(ctx: &Context, id: &str, prerelease: bool) -> Option<String> {
    let index = ctx
        .http_json(&format!(
            "https://api.nuget.org/v3-flatcontainer/{id}/index.json"
        ))
        .ok()?;
    index["versions"]
        .as_array()?
        .iter()
        .filter_map(|version| version.as_str())
        .filter(|version| prerelease || !version.contains('-'))
        .max_by_key(|version| system::release_order(version))
        .map(str::to_string)
}

fn aspire(ctx: &mut Context, prerelease: bool) -> Result<()> {
    ctx.programs.refresh_path(&ctx.platform);
    if ctx.programs.find("dotnet").is_none() {
        ctx.out
            .warn("dotnet not available yet; skipping Aspire tooling. Re-run in a new terminal.");
        return Ok(());
    }
    ctx.out.phase("Aspire tooling (CLI + project templates)");

    // Aspire dropped the workload model in 9.0; a leftover workload causes confusing restore errors.
    let workloads = ctx
        .programs
        .capture("dotnet", &["workload", "list"])
        .map(|run| run.stdout)
        .unwrap_or_default();
    if workloads
        .lines()
        .any(|line| line.trim_start().starts_with("aspire "))
    {
        ctx.out.warn("A legacy \"aspire\" dotnet workload is installed; it has been obsolete since Aspire 9.0.");
        ctx.out
            .warn("Consider removing it: dotnet workload uninstall aspire");
    }

    // `dotnet tool` only considers prereleases when asked to.
    let tool_args = |verb: &'static str| {
        let mut args = vec!["tool", verb, "--global", "Aspire.Cli"];
        if prerelease {
            args.push("--prerelease");
        }
        args
    };
    match aspire_version(&ctx.programs) {
        None => {
            ctx.out.info("aspire CLI not found.");
            if ctx.dry_run() {
                ctx.out.act(&format!(
                    "would run: dotnet {}",
                    tool_args("install").join(" ")
                ));
                ctx.out
                    .record("Aspire", Status::WouldInstall, "", "Aspire.Cli");
            } else {
                let run = ctx
                    .programs
                    .run_logged(&ctx.out, "dotnet", &tool_args("install"))?;
                if run.success() {
                    ctx.programs.refresh_path(&ctx.platform);
                    let version = aspire_version(&ctx.programs).unwrap_or_default();
                    ctx.out.ok(&format!("Aspire CLI installed ({version})."));
                    ctx.out.record("Aspire", Status::Installed, &version, "");
                } else {
                    ctx.out.fail(&format!(
                        "Aspire CLI install failed with exit code {}.",
                        run.code
                    ));
                    ctx.out.record(
                        "Aspire",
                        Status::Failed,
                        "",
                        &format!("tool install exit {}", run.code),
                    );
                }
            }
        }
        Some(_) if ctx.args.skip_updates => ctx
            .out
            .skip("Aspire CLI update suppressed by --skip-updates."),
        Some(before)
            if latest_aspire(ctx, prerelease)
                .is_some_and(|latest| !system::newer_release(&latest, &before)) =>
        {
            ctx.out.ok(&format!("Aspire CLI is up to date ({before})."));
            ctx.out.record("Aspire", Status::UpToDate, &before, "");
        }
        Some(before) => {
            ctx.out.ok(&format!("aspire CLI {before} found"));
            let latest = latest_aspire(ctx, prerelease);
            if let Some(latest) = &latest {
                ctx.out
                    .info(&format!("Update available: {before} -> {latest}"));
            }
            if ctx.dry_run() {
                ctx.out.act(&format!(
                    "would run: dotnet {}",
                    tool_args("update").join(" ")
                ));
                ctx.out.record(
                    "Aspire",
                    Status::WouldUpdate,
                    &before,
                    &latest
                        .map(|latest| format!("-> {latest}"))
                        .unwrap_or_default(),
                );
            } else {
                // `dotnet tool update` is a no-op when current, so it doubles as the check.
                let run = ctx
                    .programs
                    .run_logged(&ctx.out, "dotnet", &tool_args("update"))?;
                let after = aspire_version(&ctx.programs).unwrap_or_else(|| before.clone());
                if !run.success() {
                    ctx.out.fail(&format!(
                        "Aspire CLI update failed with exit code {}.",
                        run.code
                    ));
                    ctx.out.record(
                        "Aspire",
                        Status::Failed,
                        &before,
                        &format!("tool update exit {}", run.code),
                    );
                } else if after == before {
                    ctx.out.ok(&format!("Aspire CLI is up to date ({after})."));
                    ctx.out.record("Aspire", Status::UpToDate, &after, "");
                } else {
                    ctx.out
                        .ok(&format!("Aspire CLI updated: {before} -> {after}"));
                    ctx.out
                        .record("Aspire", Status::Updated, &after, &format!("was {before}"));
                }
            }
        }
    }

    // `dotnet new install` uninstalls and reinstalls even a current pack, so compare first.
    let installed_templates = installed_template_version(&ctx.programs, "Aspire.ProjectTemplates");
    let latest_templates = latest_nuget(ctx, "aspire.projecttemplates", prerelease);
    if let (Some(installed), Some(latest)) = (&installed_templates, &latest_templates)
        && !system::newer_release(latest, installed)
    {
        ctx.out.ok(&format!(
            "Aspire project templates are up to date ({installed})."
        ));
        return Ok(());
    }
    // Pinning the version is the only way `dotnet new install` takes a prerelease.
    let package = match &latest_templates {
        Some(latest) => format!("Aspire.ProjectTemplates::{latest}"),
        None => "Aspire.ProjectTemplates".into(),
    };
    if ctx.dry_run() {
        ctx.out
            .act(&format!("would run: dotnet new install {package}"));
        return Ok(());
    }
    let run = ctx
        .programs
        .run_logged(&ctx.out, "dotnet", &["new", "install", &package])?;
    let text = run.combined();
    if run.success() {
        ctx.out.ok("Aspire project templates installed/updated.");
    } else if text.contains("already installed") || text.contains("is already") {
        ctx.out.ok("Aspire project templates already current.");
    } else {
        ctx.out.warn(&format!(
            "Template install returned exit code {}.",
            run.code
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn eol_channels_are_dropped_and_go_live_counts_as_preview() {
        let index = serde_json::json!({ "releases-index": [
            { "channel-version": "11.0", "support-phase": "go-live" },
            { "channel-version": "10.0", "support-phase": "active" },
            { "channel-version": "7.0", "support-phase": "eol" },
        ]});
        let found: Vec<_> = channels(&index)
            .into_iter()
            .map(|channel| (channel.major, channel.preview))
            .collect();
        assert_eq!(found, [("11".to_string(), true), ("10".to_string(), false)]);
    }
}
