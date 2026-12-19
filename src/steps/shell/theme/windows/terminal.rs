use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context as _, Result};

use crate::context::Context;
use crate::options::palette::Palette;
use crate::output::Status;
use crate::steps::shell::theme::windows::app_data::{local_app_data, wsl_local_app_data};
use crate::steps::shell::theme::windows::jsonc::parse_jsonc;
use crate::steps::shell::theme::windows::settings::themed_settings;

const WT_TOOL: &str = "Windows Terminal theme";

const WT_APP_TOOL: &str = "Windows Terminal";

const WT_WINGET_ID: &str = "Microsoft.WindowsTerminal";

/// Windows Terminal reads its settings from one of these, depending on how it was installed.
const WT_PACKAGES: [&str; 2] = [
    "Microsoft.WindowsTerminal_8wekyb3d8bbwe",
    "Microsoft.WindowsTerminalPreview_8wekyb3d8bbwe",
];

const WT_UNPACKAGED: &str = r"Microsoft\Windows Terminal";

const WT_PACKAGED_SETTINGS: &str = r"LocalState\settings.json";

/// Windows 10 ships without Windows Terminal, and the classic console cannot show the theme's
/// font; Windows 11 has it inbox, where winget reports it installed.
pub fn install_windows_terminal(ctx: &mut Context) -> Result<()> {
    if ctx.packages.is_installed(&ctx.programs, WT_WINGET_ID) {
        ctx.out.ok("Windows Terminal is installed.");
        ctx.out.record(
            WT_APP_TOOL,
            Status::UpToDate,
            "",
            "updated by the Microsoft Store",
        );
        return Ok(());
    }
    if ctx.dry_run() {
        ctx.out
            .act(&format!("would run: winget install --id {WT_WINGET_ID}"));
        ctx.out.record(WT_APP_TOOL, Status::WouldInstall, "", "");
        return Ok(());
    }
    ctx.packages
        .install(&ctx.programs, WT_WINGET_ID, &ctx.out)?;
    ctx.out.ok("Windows Terminal installed.");
    ctx.out.record(WT_APP_TOOL, Status::Installed, "", "");
    Ok(())
}

/// Adds the scheme to every Windows Terminal settings file and makes it the default for all
/// profiles (cmd, PowerShell, pwsh, WSL); profiles that pin their own scheme are switched too.
/// A Terminal that never started has no settings file yet; it gets one with just the theme,
/// which Windows Terminal completes on its first start.
pub fn windows_terminal(ctx: &mut Context, palette: &Palette) -> Result<()> {
    let base = local_app_data(ctx);
    let mut files = wt_settings_files(&base);
    if files.is_empty() && ctx.packages.is_installed(&ctx.programs, WT_WINGET_ID) {
        files.push(
            base.join("Packages")
                .join(WT_PACKAGES[0])
                .join(WT_PACKAGED_SETTINGS),
        );
    }
    theme_files(ctx, palette, files)
}

/// The same from inside WSL: the Windows user's settings files, reached through `/mnt/c`.
pub fn windows_terminal_from_wsl(ctx: &mut Context, palette: &Palette) -> Result<()> {
    let Some(base) = wsl_local_app_data(&ctx.programs) else {
        ctx.out.warn("cannot locate the Windows %LOCALAPPDATA% from WSL; run devsetup on Windows to theme Windows Terminal");
        ctx.out
            .record(WT_TOOL, Status::Skipped, "", "Windows profile not found");
        return Ok(());
    };
    let files = wt_settings_files(&base);
    theme_files(ctx, palette, files)
}

fn theme_files(ctx: &mut Context, palette: &Palette, files: Vec<PathBuf>) -> Result<()> {
    if files.is_empty() {
        ctx.out
            .info("Windows Terminal not found; skipping its theme.");
        let status = if ctx.dry_run() {
            Status::WouldInstall
        } else {
            Status::Skipped
        };
        ctx.out
            .record(WT_TOOL, status, "", "after Windows Terminal is installed");
        return Ok(());
    }
    let mut changed = false;
    for path in files {
        changed |= theme_settings_file(ctx, &path, palette)?;
    }
    let status = match (changed, ctx.dry_run()) {
        (false, _) => Status::UpToDate,
        (true, true) => Status::WouldUpdate,
        (true, false) => Status::Updated,
    };
    ctx.out.record(WT_TOOL, status, "", palette.name());
    Ok(())
}

fn wt_settings_files(base: &Path) -> Vec<PathBuf> {
    let packaged = WT_PACKAGES
        .iter()
        .map(|package| base.join("Packages").join(package))
        .filter(|dir| dir.is_dir())
        .map(|dir| dir.join(WT_PACKAGED_SETTINGS));
    let unpackaged =
        Some(base.join(WT_UNPACKAGED).join("settings.json")).filter(|path| path.is_file());
    packaged.chain(unpackaged).collect()
}

/// Returns whether the file changed (or would change).
fn theme_settings_file(ctx: &Context, path: &Path, palette: &Palette) -> Result<bool> {
    let original = fs::read_to_string(path).unwrap_or_default();
    let settings = parse_jsonc(&original)
        .with_context(|| format!("cannot read {} as JSON", path.display()))?;
    let themed = themed_settings(settings.clone(), palette)?;
    if themed == settings {
        ctx.out.ok(&format!(
            "{} already uses {}",
            path.display(),
            palette.name()
        ));
        return Ok(false);
    }
    if original.contains("//") || original.contains("/*") {
        ctx.out.warn(&format!(
            "{} has comments; they are dropped (the backup keeps them)",
            path.display()
        ));
    }
    if let Some(parent) = path.parent().filter(|_| !ctx.dry_run()) {
        fs::create_dir_all(parent)?;
    }
    let text = serde_json::to_string_pretty(&themed)? + "\n";
    ctx.write_if_changed(path, &text, "Windows Terminal color scheme")
}
