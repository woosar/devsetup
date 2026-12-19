use std::fs;

use anyhow::{Context as _, Result};

use crate::context::Context;
use crate::options::palette::Palette;
use crate::output::Status;
use crate::programs::Programs;
use crate::steps::shell::theme::terminals::config_files::TOOL;
use crate::system;

const GNOME_PROFILES: &str = "/org/gnome/terminal/legacy/profiles:";

pub fn gnome_terminal(ctx: &mut Context, palette: &Palette) -> Result<()> {
    let default = ctx
        .programs
        .capture(
            "gsettings",
            &["get", "org.gnome.Terminal.ProfilesList", "default"],
        )
        .filter(|run| run.success());
    let Some(uuid) = default
        .map(|run| run.stdout().trim().trim_matches('\'').to_string())
        .filter(|uuid| !uuid.is_empty())
    else {
        ctx.out
            .warn("could not read GNOME Terminal's default profile (gsettings)");
        ctx.out.record(
            TOOL,
            Status::Failed,
            "",
            "no default GNOME Terminal profile",
        );
        return Ok(());
    };
    let base = format!("{GNOME_PROFILES}/:{uuid}/");
    let stale: Vec<(String, String)> = gnome_settings(palette)
        .into_iter()
        .filter(|(key, value)| dconf_read(&ctx.programs, &base, key) != *value)
        .collect();
    if stale.is_empty() {
        ctx.out.ok(&format!(
            "GNOME Terminal profile {uuid} already uses {}",
            palette.name()
        ));
        ctx.out.record(TOOL, Status::UpToDate, "", "");
        return Ok(());
    }
    if ctx.dry_run() {
        ctx.out.act(&format!(
            "would set {} profile keys under {base}",
            stale.len()
        ));
        ctx.out.record(TOOL, Status::WouldUpdate, "", "");
        return Ok(());
    }
    backup_dconf(ctx, &base)?;
    for (key, value) in &stale {
        ctx.programs
            .capture("dconf", &["write", &format!("{base}{key}"), value])
            .filter(|run| run.success())
            .with_context(|| format!("dconf write {key} failed"))?;
    }
    ctx.out.ok(&format!(
        "GNOME Terminal profile {uuid} now uses {}",
        palette.name()
    ));
    ctx.out.record(TOOL, Status::Updated, "", "");
    Ok(())
}

/// The profile keys, as dconf prints their values.
#[must_use]
fn gnome_settings(palette: &Palette) -> Vec<(String, String)> {
    let quoted = |hex: &str| format!("'{hex}'");
    let ansi: Vec<String> = palette.ansi().iter().map(|hex| quoted(hex)).collect();
    [
        ("use-theme-colors", "false".to_string()),
        ("background-color", quoted(palette.background())),
        ("foreground-color", quoted(palette.foreground())),
        ("palette", format!("[{}]", ansi.join(", "))),
        ("bold-color-same-as-fg", "true".into()),
        ("cursor-colors-set", "true".into()),
        ("cursor-background-color", quoted(palette.cursor())),
        ("cursor-foreground-color", quoted(palette.background())),
        ("highlight-colors-set", "true".into()),
        (
            "highlight-background-color",
            quoted(palette.selection_background()),
        ),
        (
            "highlight-foreground-color",
            quoted(palette.selection_foreground()),
        ),
    ]
    .into_iter()
    .map(|(key, value)| (key.to_string(), value))
    .collect()
}

fn dconf_read(programs: &Programs, base: &str, key: &str) -> String {
    programs
        .capture("dconf", &["read", &format!("{base}{key}")])
        .map(|run| run.stdout().trim().to_string())
        .unwrap_or_default()
}

fn backup_dconf(ctx: &Context, base: &str) -> Result<()> {
    let dump = ctx
        .programs
        .capture("dconf", &["dump", base])
        .filter(|run| run.success())
        .context("dconf dump failed")?;
    let path = ctx.platform.home().join(format!(
        ".local/share/devsetup/gnome-terminal-profile.bak-{}.dconf",
        system::utc_timestamp("%Y%m%d%H%M%S")
    ));
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(&path, dump.stdout())?;
    ctx.out.info(&format!(
        "backed up the profile -> {} (restore: dconf load {base} < file)",
        path.display()
    ));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::options::palette::OSAKA_JADE;

    #[test]
    fn gnome_palette_has_sixteen_entries() {
        let settings = gnome_settings(&OSAKA_JADE);
        let palette = &settings.iter().find(|(key, _)| key == "palette").unwrap().1;
        assert_eq!(palette.matches('#').count(), 16);
    }
}
