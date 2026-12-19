use std::fs;
use std::path::PathBuf;

use anyhow::{Context as _, Result, bail};
use serde_json::{Map, Value, json};

use crate::context::Context;
use crate::options::palette::Palette;
use crate::output::Status;
use crate::packages::PackageManager;
use crate::programs::Programs;
use crate::system;

const WT_TOOL: &str = "Windows Terminal theme";
const WT_APP_TOOL: &str = "Windows Terminal";
const WT_WINGET_ID: &str = "Microsoft.WindowsTerminal";
const CONSOLE_TOOL: &str = "console colors";
const CONSOLE_KEY: &str = r"HKCU\Console";
const COLOR_TABLE: &str = "ColorTable";

/// Windows Terminal reads its settings from one of these, depending on how it was installed.
const WT_PACKAGES: [&str; 2] = [
    "Microsoft.WindowsTerminal_8wekyb3d8bbwe",
    "Microsoft.WindowsTerminalPreview_8wekyb3d8bbwe",
];
const WT_UNPACKAGED: &str = r"Microsoft\Windows Terminal";
const WT_PACKAGED_SETTINGS: &str = r"LocalState\settings.json";

/// Windows Terminal's scheme keys for ANSI 0..7; it says purple where others say magenta.
const WT_NAMES: [&str; 8] = [
    "black", "red", "green", "yellow", "blue", "purple", "cyan", "white",
];

// windows terminal

/// Windows 10 ships without Windows Terminal, and the classic console cannot show the theme's
/// font; Windows 11 has it inbox, where winget reports it installed.
pub fn install_windows_terminal(ctx: &mut Context) -> Result<()> {
    let winget = PackageManager::Winget;
    if winget.is_installed(&ctx.programs, WT_WINGET_ID) {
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
    winget.install(&ctx.programs, WT_WINGET_ID, &ctx.out)?;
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
    if files.is_empty() && PackageManager::Winget.is_installed(&ctx.programs, WT_WINGET_ID) {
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
    ctx.out.record(WT_TOOL, status, "", palette.name);
    Ok(())
}

fn local_app_data(ctx: &Context) -> PathBuf {
    std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| ctx.platform.home.join(r"AppData\Local"))
}

/// `%LOCALAPPDATA%` of the Windows user as a WSL path. The Windows folders are not on the
/// search PATH under WSL (see `Programs::refresh_path`), so cmd.exe is called by its full path.
fn wsl_local_app_data(programs: &Programs) -> Option<PathBuf> {
    let windows = programs
        .capture(
            "/mnt/c/Windows/System32/cmd.exe",
            &["/d", "/c", "echo %LOCALAPPDATA%"],
        )
        .filter(|run| run.success())?;
    let windows = windows
        .stdout
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty() && !line.contains('%'))?
        .to_string();
    let linux = programs
        .capture("wslpath", &["-u", &windows])
        .filter(|run| run.success())?;
    Some(PathBuf::from(linux.stdout.trim())).filter(|path| path.is_dir())
}

fn wt_settings_files(base: &std::path::Path) -> Vec<PathBuf> {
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
fn theme_settings_file(ctx: &Context, path: &PathBuf, palette: &Palette) -> Result<bool> {
    let original = fs::read_to_string(path).unwrap_or_default();
    let settings = parse_jsonc(&original)
        .with_context(|| format!("cannot read {} as JSON", path.display()))?;
    let themed = themed_settings(settings.clone(), palette)?;
    if themed == settings {
        ctx.out
            .ok(&format!("{} already uses {}", path.display(), palette.name));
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

/// Windows Terminal accepts comments and trailing commas; serde_json does not.
fn parse_jsonc(text: &str) -> Result<Value> {
    if text.trim().is_empty() {
        return Ok(json!({}));
    }
    Ok(serde_json::from_str(&strip_trailing_commas(
        &strip_comments(text),
    ))?)
}

fn strip_comments(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    let mut in_string = false;
    while let Some(c) = chars.next() {
        match (in_string, c, chars.peek()) {
            (true, '\\', _) => {
                out.push(c);
                out.extend(chars.next());
            }
            (_, '"', _) => {
                in_string = !in_string;
                out.push(c);
            }
            (false, '/', Some('/')) => skip_line(&mut chars),
            (false, '/', Some('*')) => skip_block(&mut chars),
            _ => out.push(c),
        }
    }
    out
}

fn skip_line(chars: &mut std::iter::Peekable<std::str::Chars>) {
    for c in chars.by_ref() {
        if c == '\n' {
            return;
        }
    }
}

fn skip_block(chars: &mut std::iter::Peekable<std::str::Chars>) {
    chars.next();
    let mut previous = ' ';
    for c in chars.by_ref() {
        if previous == '*' && c == '/' {
            return;
        }
        previous = c;
    }
}

fn strip_trailing_commas(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let closes_next = |index: usize| {
        chars[index + 1..]
            .iter()
            .find(|c| !c.is_whitespace())
            .is_some_and(|c| *c == '}' || *c == ']')
    };
    let mut in_string = false;
    let mut escaped = false;
    let mut out = String::with_capacity(text.len());
    for (index, c) in chars.iter().enumerate() {
        let trailing = !in_string && *c == ',' && closes_next(index);
        in_string ^= *c == '"' && !escaped;
        escaped = *c == '\\' && !escaped;
        if !trailing {
            out.push(*c);
        }
    }
    out
}

fn themed_settings(mut settings: Value, palette: &Palette) -> Result<Value> {
    let root = settings
        .as_object_mut()
        .context("settings.json is not a JSON object")?;
    upsert_scheme(root, palette);
    set_profile_schemes(root, palette.name)?;
    Ok(settings)
}

fn upsert_scheme(root: &mut Map<String, Value>, palette: &Palette) {
    let schemes = root.entry("schemes").or_insert_with(|| json!([]));
    let Some(list) = schemes.as_array_mut() else {
        *schemes = json!([wt_scheme(palette)]);
        return;
    };
    let scheme = wt_scheme(palette);
    match list
        .iter_mut()
        .find(|existing| existing["name"] == palette.name)
    {
        Some(existing) => *existing = scheme,
        None => list.push(scheme),
    }
}

fn wt_scheme(palette: &Palette) -> Value {
    let mut scheme = Map::new();
    scheme.insert("name".into(), palette.name.into());
    scheme.insert("background".into(), palette.background.into());
    scheme.insert("foreground".into(), palette.foreground.into());
    scheme.insert("cursorColor".into(), palette.cursor.into());
    scheme.insert(
        "selectionBackground".into(),
        palette.selection_background.into(),
    );
    for (index, name) in WT_NAMES.iter().enumerate() {
        scheme.insert((*name).into(), palette.normal(index).into());
        scheme.insert(
            format!("bright{}{}", name[..1].to_uppercase(), &name[1..]),
            palette.bright(index).into(),
        );
    }
    Value::Object(scheme)
}

fn set_profile_schemes(root: &mut Map<String, Value>, name: &str) -> Result<()> {
    let profiles = root.entry("profiles").or_insert_with(|| json!({}));
    let Some(profiles) = profiles.as_object_mut() else {
        bail!(
            "settings.json uses the old list-only \"profiles\" format; open Windows Terminal once to migrate it"
        );
    };
    let defaults = profiles.entry("defaults").or_insert_with(|| json!({}));
    if let Some(defaults) = defaults.as_object_mut() {
        defaults.insert("colorScheme".into(), name.into());
    }
    // Generated profiles (WSL distros, and the Ubuntu fragment with its own Ubuntu-ColorScheme)
    // carry a `source` and may get a scheme from outside settings.json that beats the defaults,
    // so they are pinned explicitly.
    let pinned = profiles
        .get_mut("list")
        .and_then(Value::as_array_mut)
        .into_iter()
        .flatten()
        .filter_map(Value::as_object_mut);
    pinned
        .filter(|profile| profile.contains_key("colorScheme") || profile.contains_key("source"))
        .for_each(|profile| {
            profile.insert("colorScheme".into(), name.into());
        });
    Ok(())
}

// console host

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
            .ok(&format!("console colors already {}", palette.name));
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
        .map(|run| run.stdout)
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
        .map(|run| run.stdout)
        .unwrap_or_default();
    let mut table = [0u32; 16];
    listing
        .lines()
        .filter_map(parse_color_value)
        .for_each(|(index, value)| table[index] = value);
    table
}

/// `    ColorTable03    REG_DWORD    0x7f7f00` as (3, 0x7f7f00).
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
    use crate::options::palette::OSAKA_JADE;

    #[test]
    fn reads_settings_with_comments_and_trailing_commas() {
        let text = "{\n  // comment\n  \"a\": \"http://x\", /* block */\n  \"b\": [1, 2,],\n}\n";
        assert_eq!(
            parse_jsonc(text).unwrap(),
            json!({"a": "http://x", "b": [1, 2]})
        );
    }

    #[test]
    fn adds_scheme_and_default_and_switches_pinned_profiles() {
        let settings = json!({
            "profiles": {"defaults": {"font": {"face": "Meslo"}}, "list": [{"name": "cmd", "colorScheme": "Campbell"}, {"name": "pwsh"}, {"name": "Ubuntu", "source": "CanonicalGroupLimited.Ubuntu_79rhkp1fndgsc"}]},
            "schemes": [{"name": "Osaka Jade", "background": "#000000"}]
        });
        let themed = themed_settings(settings, &OSAKA_JADE).unwrap();
        assert_eq!(themed["profiles"]["defaults"]["colorScheme"], "Osaka Jade");
        assert_eq!(themed["profiles"]["defaults"]["font"]["face"], "Meslo");
        assert_eq!(themed["profiles"]["list"][0]["colorScheme"], "Osaka Jade");
        assert!(themed["profiles"]["list"][1].get("colorScheme").is_none());
        assert_eq!(themed["profiles"]["list"][2]["colorScheme"], "Osaka Jade");
        assert_eq!(themed["schemes"].as_array().unwrap().len(), 1);
        assert_eq!(themed["schemes"][0]["brightPurple"], OSAKA_JADE.bright(5));
        assert_eq!(
            themed_settings(themed.clone(), &OSAKA_JADE).unwrap(),
            themed
        );
    }

    #[test]
    fn empty_settings_get_a_minimal_file() {
        let themed = themed_settings(parse_jsonc("").unwrap(), &OSAKA_JADE).unwrap();
        assert_eq!(themed["profiles"]["defaults"]["colorScheme"], "Osaka Jade");
    }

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
