use std::fs;

use anyhow::{Context as _, Result};

use crate::context::Context;
use crate::options::palette::Palette;
use crate::output::Status;
use crate::programs::Programs;
use crate::steps::shell::theme::windows::app_data::local_app_data;
use crate::system;

const CONSOLE_TOOL: &str = "console colors";

const CONSOLE_KEY: &str = r"HKCU\Console";

const COLOR_TABLE: &str = "ColorTable";

/// The classic console window (conhost) keeps its colours in the registry: the defaults under
/// HKCU\Console and per-program overrides in its subkeys.
pub fn console_colors(ctx: &mut Context, palette: &Palette) -> Result<()> {
    let wanted = palette.console_table();
    let stale: Vec<String> = console_keys(&ctx.programs)
        .into_iter()
        .filter(|key| color_table(&ctx.programs, key) != wanted)
        .collect();
    if stale.is_empty() {
        ctx.out
            .ok(&format!("console colors already {}", palette.name()));
        ctx.out.record(CONSOLE_TOOL, Status::UpToDate, "", "");
        return Ok(());
    }
    if ctx.dry_run() {
        ctx.out.act(&format!(
            "would set the console color table in {}",
            stale.join(", ")
        ));
        ctx.out.record(CONSOLE_TOOL, Status::WouldUpdate, "", "");
        return Ok(());
    }
    backup_console(ctx)?;
    for key in &stale {
        write_color_table(&ctx.programs, key, &wanted)?;
    }
    ctx.out
        .ok(&format!("console colors set in {} key(s)", stale.len()));
    ctx.out
        .record(CONSOLE_TOOL, Status::Updated, "", "new console windows");
    Ok(())
}

/// HKCU\Console plus each subkey that overrides the colour table.
fn console_keys(programs: &Programs) -> Vec<String> {
    let listing = programs
        .capture("reg", &["query", CONSOLE_KEY])
        .map(|run| run.stdout().to_string())
        .unwrap_or_default();
    let subkeys = listing
        .lines()
        .map(str::trim)
        .filter(|line| line.starts_with(r"HKEY_CURRENT_USER\Console\"))
        .map(str::to_string);
    let overriding =
        subkeys.filter(|key| !color_table(programs, key).iter().all(|value| *value == 0));
    std::iter::once(CONSOLE_KEY.to_string())
        .chain(overriding)
        .collect()
}

/// The key's 16 ColorTable values; missing ones read as 0.
fn color_table(programs: &Programs, key: &str) -> [u32; 16] {
    let listing = programs
        .capture("reg", &["query", key])
        .map(|run| run.stdout().to_string())
        .unwrap_or_default();
    let mut table = [0u32; 16];
    listing
        .lines()
        .filter_map(parse_color_value)
        .for_each(|(index, value)| table[index] = value);
    table
}

/// `    ColorTable03    REG_DWORD    0x7f7f00` as (3, 0x7f7f00).
#[must_use]
fn parse_color_value(line: &str) -> Option<(usize, u32)> {
    let mut words = line.split_whitespace();
    let index = words
        .next()?
        .strip_prefix(COLOR_TABLE)?
        .parse::<usize>()
        .ok()
        .filter(|index| *index < 16)?;
    let value = words.nth(1)?.strip_prefix("0x")?;
    Some((index, u32::from_str_radix(value, 16).ok()?))
}

fn write_color_table(programs: &Programs, key: &str, table: &[u32; 16]) -> Result<()> {
    for (index, value) in table.iter().enumerate() {
        let name = format!("{COLOR_TABLE}{index:02}");
        programs
            .capture(
                "reg",
                &[
                    "add",
                    key,
                    "/v",
                    &name,
                    "/t",
                    "REG_DWORD",
                    "/d",
                    &value.to_string(),
                    "/f",
                ],
            )
            .filter(|run| run.success())
            .with_context(|| format!("reg add {key} {name} failed"))?;
    }
    Ok(())
}

fn backup_console(ctx: &Context) -> Result<()> {
    let path = local_app_data(ctx).join("devsetup").join(format!(
        "console-colors.bak-{}.reg",
        system::utc_timestamp("%Y%m%d%H%M%S")
    ));
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let path_text = path.display().to_string();
    ctx.programs
        .capture("reg", &["export", CONSOLE_KEY, &path_text, "/y"])
        .filter(|run| run.success())
        .context("reg export HKCU\\Console failed")?;
    ctx.out.info(&format!(
        "backed up HKCU\\Console -> {path_text} (restore: reg import)"
    ));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_reg_query_lines() {
        assert_eq!(
            parse_color_value("    ColorTable03    REG_DWORD    0x7f7f00"),
            Some((3, 0x7f7f00))
        );
        assert_eq!(
            parse_color_value("    ScreenColors    REG_DWORD    0x7"),
            None
        );
    }
}
