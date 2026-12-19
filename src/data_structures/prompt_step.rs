use std::fs;
use std::path::PathBuf;

use anyhow::Result;

use crate::context::Context;
use crate::data_structures::Step;
use crate::options::THEME_SLUGS;
use crate::output::Status;
use crate::programs::Programs;
use crate::system::{self, Platform};

const OH_MY_POSH_ID: &str = "JanDeDobbeleer.OhMyPosh";
const THEME: &str = include_str!("../../assets/powerlevel10k_lean.omp.json");
const PROFILE: &str = include_str!("../../assets/Microsoft.PowerShell_profile.ps1");
const MODULE: &str = "Terminal-Icons";
/// Where the profile lists the themes its `theme` command offers.
const THEMES_MARK: &str = "__DEVSETUP_THEMES__";

/// The PowerShell counterpart of zsh + powerlevel10k: oh-my-posh with the bundled
/// powerlevel10k-lean theme, Terminal-Icons, a Meslo Nerd Font and the bundled profile
/// (PSReadLine autosuggestions, oh-my-zsh style git aliases).
pub struct PromptStep;

impl Step for PromptStep {
    fn id(&self) -> &'static str {
        "prompt"
    }

    fn label(&self, _ctx: &Context) -> String {
        "PowerShell prompt (oh-my-posh + powerlevel10k theme, Terminal-Icons, Nerd Font, profile)"
            .into()
    }

    fn supports(&self, platform: &Platform) -> bool {
        platform.is_windows()
    }

    fn run(&self, ctx: &mut Context) -> Result<()> {
        ctx.ensure_system_package("oh-my-posh", OH_MY_POSH_ID, "oh-my-posh", &["version"])?;

        ctx.out.phase("oh-my-posh theme");
        let theme = ctx
            .platform
            .home
            .join(".config")
            .join("ohmyposh")
            .join("powerlevel10k_lean.omp.json");
        ctx.ensure_file("omp theme", &theme, THEME)?;

        ctx.out.phase(&format!("{MODULE} module"));
        let shells: Vec<&str> = ["powershell", "pwsh"]
            .into_iter()
            .filter(|shell| ctx.programs.find(shell).is_some())
            .collect();
        for shell in &shells {
            terminal_icons(ctx, shell)?;
        }

        ctx.out.phase("Nerd Font");
        nerd_font(ctx)?;

        ctx.out.phase("PowerShell profile");
        for shell in &shells {
            let Some(path) = profile_path(&ctx.programs, shell) else {
                ctx.out
                    .warn(&format!("could not determine the {shell} profile path"));
                continue;
            };
            ctx.out.info(&format!("{shell}: {}", path.display()));
            ctx.ensure_file(&format!("{shell} profile"), &path, &profile())?;
        }
        Ok(())
    }
}

/// The bundled profile with the theme names filled in.
fn profile() -> String {
    let themes = THEME_SLUGS.map(|slug| format!("'{slug}'")).join(", ");
    PROFILE.replace(THEMES_MARK, &themes)
}

fn powershell(programs: &Programs, shell: &str, script: &str) -> Option<String> {
    programs
        .capture(
            shell,
            &["-NoProfile", "-NonInteractive", "-Command", script],
        )
        .filter(|run| run.success())
        .map(|run| run.stdout.trim().to_string())
}

/// `$PROFILE` as the shell resolves it (Documents may be redirected to OneDrive).
fn profile_path(programs: &Programs, shell: &str) -> Option<PathBuf> {
    powershell(programs, shell, "$PROFILE")
        .filter(|path| !path.is_empty())
        .map(PathBuf::from)
}

fn terminal_icons(ctx: &mut Context, shell: &str) -> Result<()> {
    let tool = format!("{MODULE} ({shell})");
    let installed = powershell(
        &ctx.programs,
        shell,
        &format!("$m = Get-Module -ListAvailable {MODULE} | Sort-Object Version -Descending | Select-Object -First 1; if ($m) {{ $m.Version.ToString() }}"),
    )
    .filter(|version| !version.is_empty());
    let latest = latest_gallery_version(ctx, MODULE);

    let action = match (&installed, &latest) {
        (Some(version), _) if ctx.args.skip_updates => {
            ctx.out.ok(&format!("{tool} {version} installed"));
            ctx.out.record(&tool, Status::Skipped, version, "");
            return Ok(());
        }
        (Some(version), Some(latest))
            if system::version_at_least(version, latest) != Some(false) =>
        {
            ctx.out.ok(&format!("{tool} is up to date ({version})."));
            ctx.out.record(&tool, Status::UpToDate, version, "");
            return Ok(());
        }
        (Some(version), None) => {
            ctx.out.ok(&format!(
                "{tool} {version} installed (PowerShell Gallery unreachable, no update check)"
            ));
            ctx.out
                .record(&tool, Status::UpToDate, version, "gallery unreachable");
            return Ok(());
        }
        (Some(_), Some(_)) => "update",
        (None, _) => "install",
    };
    let target = latest.clone().unwrap_or_else(|| "latest".into());
    if ctx.dry_run() {
        ctx.out.act(&format!(
            "would {action} {MODULE} {target} for {shell} (CurrentUser scope)"
        ));
        let status = if installed.is_some() {
            Status::WouldUpdate
        } else {
            Status::WouldInstall
        };
        ctx.out.record(
            &tool,
            status,
            installed.as_deref().unwrap_or_default(),
            &format!("-> {target}"),
        );
        return Ok(());
    }
    // NuGet provider first, or Install-Module stops at an interactive prompt.
    let script = format!(
        "Install-PackageProvider -Name NuGet -MinimumVersion 2.8.5.201 -Scope CurrentUser -Force | Out-Null; \
         Install-Module {MODULE} -Scope CurrentUser -Force -AllowClobber"
    );
    let run = ctx.programs.run_logged(
        &ctx.out,
        shell,
        &["-NoProfile", "-NonInteractive", "-Command", &script],
    )?;
    if !run.success() {
        ctx.out.fail(&format!(
            "Install-Module {MODULE} failed with exit code {}",
            run.code
        ));
        ctx.out.record(
            &tool,
            Status::Failed,
            installed.as_deref().unwrap_or_default(),
            "Install-Module failed",
        );
        return Ok(());
    }
    let status = if installed.is_some() {
        Status::Updated
    } else {
        Status::Installed
    };
    ctx.out.ok(&format!("{tool} {target} ready"));
    ctx.out.record(
        &tool,
        status,
        &target,
        &installed
            .map(|version| format!("was {version}"))
            .unwrap_or_default(),
    );
    Ok(())
}

/// The newest version of a module on the PowerShell Gallery (OData feed).
fn latest_gallery_version(ctx: &Context, module: &str) -> Option<String> {
    let url = format!(
        "https://www.powershellgallery.com/api/v2/FindPackagesById()?id='{module}'&$filter=IsLatestVersion"
    );
    let feed = ctx.http_text(&url).ok()?;
    let start = feed.find("<d:Version>")? + "<d:Version>".len();
    let end = feed[start..].find("</d:Version>")? + start;
    Some(feed[start..end].trim().to_string())
}

fn nerd_font(ctx: &mut Context) -> Result<()> {
    let dirs: Vec<PathBuf> = [
        std::env::var_os("LOCALAPPDATA").map(|dir| {
            PathBuf::from(dir)
                .join("Microsoft")
                .join("Windows")
                .join("Fonts")
        }),
        std::env::var_os("WINDIR").map(|dir| PathBuf::from(dir).join("Fonts")),
    ]
    .into_iter()
    .flatten()
    .collect();
    let found = dirs
        .iter()
        .filter_map(|dir| fs::read_dir(dir).ok())
        .flatten()
        .flatten()
        .find_map(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            (name.contains("Meslo") && name.contains("Nerd")).then_some(name)
        });
    if let Some(name) = found {
        ctx.out.ok(&format!("Meslo Nerd Font installed ({name})"));
        ctx.out.record("Nerd Font", Status::UpToDate, "", "Meslo");
        return Ok(());
    }
    if ctx.dry_run() {
        ctx.out
            .act("would run: oh-my-posh font install meslo --headless");
        ctx.out
            .record("Nerd Font", Status::WouldInstall, "", "Meslo");
        return Ok(());
    }
    let run = ctx.programs.run_logged(
        &ctx.out,
        "oh-my-posh",
        &["font", "install", "meslo", "--headless"],
    )?;
    if run.success() {
        ctx.out.ok("Meslo Nerd Font installed.");
        ctx.out.info("Windows Terminal: Settings > Profiles > Defaults > Appearance > Font face > \"MesloLGM Nerd Font\"");
        ctx.out.record("Nerd Font", Status::Installed, "", "Meslo");
    } else {
        ctx.out.fail(&format!(
            "oh-my-posh font install failed with exit code {}",
            run.code
        ));
        ctx.out
            .record("Nerd Font", Status::Failed, "", "oh-my-posh font install");
    }
    Ok(())
}
