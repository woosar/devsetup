use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context as _, Result};

use crate::context::Context;
use crate::options::palette::{ANSI_NAMES, Palette, rgb};
use crate::output::Status;
use crate::programs::Programs;
use crate::steps::shell::theme::windows_terminal;
use crate::system;

/// A terminal emulator devsetup knows how to theme on Linux.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Emulator {
    Alacritty,
    Ghostty,
    Kitty,
    GnomeTerminal,
    Konsole,
    /// Windows Terminal around a WSL shell: its Windows settings files are themed via /mnt/c.
    WindowsTerminal,
}

/// Variables each terminal sets for the programs it starts, checked in this order.
const MARKERS: [(&str, Emulator); 8] = [
    ("WT_SESSION", Emulator::WindowsTerminal),
    ("KITTY_WINDOW_ID", Emulator::Kitty),
    ("GHOSTTY_RESOURCES_DIR", Emulator::Ghostty),
    ("ALACRITTY_WINDOW_ID", Emulator::Alacritty),
    ("ALACRITTY_SOCKET", Emulator::Alacritty),
    ("KONSOLE_VERSION", Emulator::Konsole),
    ("GNOME_TERMINAL_SCREEN", Emulator::GnomeTerminal),
    ("GNOME_TERMINAL_SERVICE", Emulator::GnomeTerminal),
];

/// Process names of the terminals, for when the environment does not say (tmux, sudo, ssh).
const PROCESSES: [(&str, Emulator); 5] = [
    ("alacritty", Emulator::Alacritty),
    ("ghostty", Emulator::Ghostty),
    ("kitty", Emulator::Kitty),
    ("gnome-terminal-", Emulator::GnomeTerminal),
    ("konsole", Emulator::Konsole),
];

/// Enough to pass any shell, tmux and sudo between devsetup and its terminal.
const MAX_ANCESTORS: usize = 16;

const TOOL: &str = "terminal theme";

impl Emulator {
    /// The terminal devsetup is running in, from the environment it inherited.
    pub fn detect() -> Option<Self> {
        MARKERS
            .iter()
            .find(|(variable, _)| std::env::var_os(variable).is_some())
            .map(|(_, terminal)| *terminal)
            .or_else(Self::from_ancestors)
    }

    /// The first terminal among devsetup's parent processes.
    fn from_ancestors() -> Option<Self> {
        std::iter::successors(parent_of(std::process::id()), |pid| parent_of(*pid))
            .take(MAX_ANCESTORS)
            .filter_map(process_name)
            .find_map(|name| {
                PROCESSES
                    .iter()
                    .find(|(prefix, _)| name.starts_with(prefix))
                    .map(|(_, emulator)| *emulator)
            })
    }

    pub fn name(self) -> &'static str {
        match self {
            Emulator::Alacritty => "Alacritty",
            Emulator::Ghostty => "Ghostty",
            Emulator::Kitty => "kitty",
            Emulator::GnomeTerminal => "GNOME Terminal",
            Emulator::Konsole => "Konsole",
            Emulator::WindowsTerminal => "Windows Terminal",
        }
    }

    pub fn apply(self, ctx: &mut Context, palette: &Palette) -> Result<()> {
        let home = ctx.platform.home.clone();
        match self {
            Emulator::Alacritty => write_files(ctx, alacritty_files(&home, palette)),
            Emulator::Ghostty => write_files(ctx, ghostty_files(&home, palette)),
            Emulator::Kitty => write_files(ctx, kitty_files(&home, palette)),
            Emulator::Konsole => write_files(ctx, konsole_files(&home, palette)),
            Emulator::GnomeTerminal => gnome_terminal(ctx, palette),
            Emulator::WindowsTerminal => windows_terminal::windows_terminal_from_wsl(ctx, palette),
        }
    }
}

/// The parent of `pid` from `/proc/<pid>/stat`; the name field may hold spaces, so the
/// parent is read after its closing parenthesis.
fn parent_of(pid: u32) -> Option<u32> {
    let stat = fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    let after_name = &stat[stat.rfind(')')? + 1..];
    after_name
        .split_whitespace()
        .nth(1)?
        .parse()
        .ok()
        .filter(|parent| *parent > 1)
}

fn process_name(pid: u32) -> Option<String> {
    fs::read_to_string(format!("/proc/{pid}/comm"))
        .ok()
        .map(|name| name.trim().to_string())
}

// files

/// Writes each (path, new content) pair that differs, with a backup, and records the result.
fn write_files(ctx: &mut Context, files: Result<Vec<(PathBuf, String)>>) -> Result<()> {
    let mut changed = false;
    for (path, content) in files? {
        changed |= write_file(ctx, &path, &content)?;
    }
    let status = match (changed, ctx.dry_run()) {
        (false, _) => Status::UpToDate,
        (true, true) => Status::WouldUpdate,
        (true, false) => Status::Updated,
    };
    if !changed {
        ctx.out.ok("terminal theme is current");
    }
    ctx.out.record(TOOL, status, "", "");
    Ok(())
}

fn write_file(ctx: &Context, path: &Path, content: &str) -> Result<bool> {
    if let Some(parent) = path.parent().filter(|_| !ctx.dry_run()) {
        fs::create_dir_all(parent)
            .with_context(|| format!("cannot create {}", parent.display()))?;
    }
    ctx.write_if_changed(path, content, "terminal theme")
}

fn read(path: &Path) -> String {
    fs::read_to_string(path).unwrap_or_default()
}

// alacritty

fn alacritty_files(home: &Path, palette: &Palette) -> Result<Vec<(PathBuf, String)>> {
    let dir = home.join(".config/alacritty");
    let theme = dir.join("themes").join(format!("{}.toml", palette.slug));
    let config = dir.join("alacritty.toml");
    let import = format!("~/.config/alacritty/themes/{}.toml", palette.slug);
    let config_text = alacritty_import(&read(&config), &import);
    Ok(vec![
        (theme, alacritty_theme(palette)),
        (config, config_text),
    ])
}

fn alacritty_theme(palette: &Palette) -> String {
    let group = |title: &str, pick: fn(&Palette, usize) -> &'static str| {
        let entries: String = ANSI_NAMES
            .iter()
            .enumerate()
            .map(|(index, name)| format!("{name} = \"{}\"\n", pick(palette, index)))
            .collect();
        format!("[colors.{title}]\n{entries}")
    };
    format!(
        "# {} — written by devsetup\n[colors.primary]\nbackground = \"{}\"\nforeground = \"{}\"\n\n[colors.cursor]\ntext = \"{}\"\ncursor = \"{}\"\n\n[colors.selection]\ntext = \"{}\"\nbackground = \"{}\"\n\n{}\n{}",
        palette.name,
        palette.background,
        palette.foreground,
        palette.background,
        palette.cursor,
        palette.selection_foreground,
        palette.selection_background,
        group("normal", Palette::normal),
        group("bright", Palette::bright),
    )
}

/// Adds `import` to `[general] import = [...]`, the one place Alacritty reads theme files from.
fn alacritty_import(text: &str, import: &str) -> String {
    if text.contains(import) {
        return text.to_string();
    }
    let entry = format!("\"{import}\"");
    let mut lines: Vec<String> = text.lines().map(str::to_string).collect();
    let import_line = lines
        .iter()
        .position(|line| line.trim_start().starts_with("import") && line.contains('['));
    let general = lines.iter().position(|line| line.trim() == "[general]");
    match (import_line, general) {
        (Some(index), _) => {
            lines[index] = lines[index]
                .replacen('[', &format!("[{entry}, "), 1)
                .replace(", ]", "]")
        }
        (None, Some(index)) => lines.insert(index + 1, format!("import = [{entry}]")),
        (None, None) => drop(lines.splice(
            0..0,
            [
                String::from("[general]"),
                format!("import = [{entry}]"),
                String::new(),
            ],
        )),
    }
    lines.join("\n") + "\n"
}

// ghostty

fn ghostty_files(home: &Path, palette: &Palette) -> Result<Vec<(PathBuf, String)>> {
    let dir = home.join(".config/ghostty");
    let config = ["config.ghostty", "config"]
        .iter()
        .map(|name| dir.join(name))
        .find(|path| path.is_file())
        .unwrap_or_else(|| dir.join("config"));
    let theme = dir.join("themes").join(palette.slug);
    let config_text = set_assignment(&read(&config), "theme", palette.slug);
    Ok(vec![(theme, ghostty_theme(palette)), (config, config_text)])
}

fn ghostty_theme(palette: &Palette) -> String {
    let entries: String = palette
        .ansi
        .iter()
        .enumerate()
        .map(|(index, color)| format!("palette = {index}={color}\n"))
        .collect();
    format!(
        "# {} — written by devsetup\nbackground = {}\nforeground = {}\ncursor-color = {}\nselection-background = {}\nselection-foreground = {}\n{entries}",
        palette.name,
        palette.background,
        palette.foreground,
        palette.cursor,
        palette.selection_background,
        palette.selection_foreground
    )
}

/// Sets `key = value` in a flat `key = value` config, replacing the first such line.
fn set_assignment(text: &str, key: &str, value: &str) -> String {
    let wanted = format!("{key} = {value}");
    let is_key = |line: &str| {
        line.split('=')
            .next()
            .is_some_and(|name| name.trim() == key)
    };
    let mut lines: Vec<String> = text.lines().map(str::to_string).collect();
    match lines.iter().position(|line| is_key(line)) {
        Some(index) => lines[index] = wanted,
        None => lines.push(wanted),
    }
    lines.join("\n") + "\n"
}

// kitty

fn kitty_files(home: &Path, palette: &Palette) -> Result<Vec<(PathBuf, String)>> {
    let dir = home.join(".config/kitty");
    let theme_name = format!("{}.conf", palette.slug);
    let config = dir.join("kitty.conf");
    let include = format!("include {theme_name}");
    let current = read(&config);
    // Last wins in kitty, so the include goes at the end to override earlier colours.
    let config_text = if current.lines().any(|line| line.trim() == include) {
        current
    } else {
        format!("{}\n{include}\n", current.trim_end())
    };
    Ok(vec![
        (dir.join(theme_name), kitty_theme(palette)),
        (config, config_text),
    ])
}

fn kitty_theme(palette: &Palette) -> String {
    let entries: String = palette
        .ansi
        .iter()
        .enumerate()
        .map(|(index, color)| format!("color{index} {color}\n"))
        .collect();
    format!(
        "# {} — written by devsetup\nforeground {}\nbackground {}\ncursor {}\ncursor_text_color {}\nselection_foreground {}\nselection_background {}\n{entries}",
        palette.name,
        palette.foreground,
        palette.background,
        palette.cursor,
        palette.background,
        palette.selection_foreground,
        palette.selection_background
    )
}

// konsole

const KONSOLE_PROFILE: &str = "devsetup.profile";

fn konsole_files(home: &Path, palette: &Palette) -> Result<Vec<(PathBuf, String)>> {
    let data = home.join(".local/share/konsole");
    let scheme_name = palette.name.replace(' ', "");
    let konsolerc = home.join(".config/konsolerc");
    let rc_text = read(&konsolerc);
    let default_profile = ini_value(&rc_text, "Desktop Entry", "DefaultProfile");
    let profile_name = default_profile
        .clone()
        .unwrap_or_else(|| KONSOLE_PROFILE.into());
    let profile = data.join(&profile_name);
    let mut profile_text = read(&profile);
    if default_profile.is_none() {
        profile_text = set_ini(
            &set_ini(&profile_text, "General", "Name", "devsetup"),
            "General",
            "Parent",
            "FALLBACK/",
        );
    }
    let mut files = vec![
        (
            data.join(format!("{scheme_name}.colorscheme")),
            konsole_scheme(palette),
        ),
        (
            profile,
            set_ini(&profile_text, "Appearance", "ColorScheme", &scheme_name),
        ),
    ];
    if default_profile.is_none() {
        files.push((
            konsolerc,
            set_ini(&rc_text, "Desktop Entry", "DefaultProfile", KONSOLE_PROFILE),
        ));
    }
    Ok(files)
}

fn konsole_scheme(palette: &Palette) -> String {
    let color = |section: String, hex: &str| {
        let (r, g, b) = rgb(hex);
        format!("[{section}]\nColor={r},{g},{b}\n\n")
    };
    let ansi: String = (0..8)
        .map(|index| {
            color(format!("Color{index}"), palette.normal(index))
                + &color(format!("Color{index}Intense"), palette.bright(index))
        })
        .collect();
    format!(
        "{}{}{}{}{ansi}[General]\nDescription={}\nOpacity=1\n",
        color("Background".into(), palette.background),
        color("BackgroundIntense".into(), palette.background),
        color("Foreground".into(), palette.foreground),
        color("ForegroundIntense".into(), palette.cursor),
        palette.name
    )
}

fn ini_value(text: &str, section: &str, key: &str) -> Option<String> {
    let header = format!("[{section}]");
    text.lines()
        .skip_while(|line| line.trim() != header)
        .skip(1)
        .take_while(|line| !line.trim_start().starts_with('['))
        .find_map(|line| {
            line.split_once('=')
                .filter(|(name, _)| name.trim() == key)
                .map(|(_, value)| value.trim().to_string())
        })
}

/// Sets `key=value` inside `[section]`, adding the line or the section when missing.
fn set_ini(text: &str, section: &str, key: &str, value: &str) -> String {
    let header = format!("[{section}]");
    let wanted = format!("{key}={value}");
    let mut lines: Vec<String> = text.lines().map(str::to_string).collect();
    let Some(start) = lines.iter().position(|line| line.trim() == header) else {
        let separator = if lines.is_empty() { "" } else { "\n" };
        return format!("{}{separator}{header}\n{wanted}\n", text.trim_end());
    };
    let end = lines
        .iter()
        .skip(start + 1)
        .position(|line| line.trim_start().starts_with('['))
        .map_or(lines.len(), |offset| start + 1 + offset);
    let existing = (start + 1..end).find(|index| {
        lines[*index]
            .split_once('=')
            .is_some_and(|(name, _)| name.trim() == key)
    });
    match existing {
        Some(index) => lines[index] = wanted,
        None => lines.insert(start + 1, wanted),
    }
    lines.join("\n") + "\n"
}

// gnome terminal

const GNOME_PROFILES: &str = "/org/gnome/terminal/legacy/profiles:";

fn gnome_terminal(ctx: &mut Context, palette: &Palette) -> Result<()> {
    let default = ctx
        .programs
        .capture(
            "gsettings",
            &["get", "org.gnome.Terminal.ProfilesList", "default"],
        )
        .filter(|run| run.success());
    let Some(uuid) = default
        .map(|run| run.stdout.trim().trim_matches('\'').to_string())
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
            palette.name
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
        palette.name
    ));
    ctx.out.record(TOOL, Status::Updated, "", "");
    Ok(())
}

/// The profile keys, as dconf prints their values.
fn gnome_settings(palette: &Palette) -> Vec<(String, String)> {
    let quoted = |hex: &str| format!("'{hex}'");
    let ansi: Vec<String> = palette.ansi.iter().map(|hex| quoted(hex)).collect();
    [
        ("use-theme-colors", "false".to_string()),
        ("background-color", quoted(palette.background)),
        ("foreground-color", quoted(palette.foreground)),
        ("palette", format!("[{}]", ansi.join(", "))),
        ("bold-color-same-as-fg", "true".into()),
        ("cursor-colors-set", "true".into()),
        ("cursor-background-color", quoted(palette.cursor)),
        ("cursor-foreground-color", quoted(palette.background)),
        ("highlight-colors-set", "true".into()),
        (
            "highlight-background-color",
            quoted(palette.selection_background),
        ),
        (
            "highlight-foreground-color",
            quoted(palette.selection_foreground),
        ),
    ]
    .into_iter()
    .map(|(key, value)| (key.to_string(), value))
    .collect()
}

fn dconf_read(programs: &Programs, base: &str, key: &str) -> String {
    programs
        .capture("dconf", &["read", &format!("{base}{key}")])
        .map(|run| run.stdout.trim().to_string())
        .unwrap_or_default()
}

fn backup_dconf(ctx: &Context, base: &str) -> Result<()> {
    let dump = ctx
        .programs
        .capture("dconf", &["dump", base])
        .filter(|run| run.success())
        .context("dconf dump failed")?;
    let path = ctx.platform.home.join(format!(
        ".local/share/devsetup/gnome-terminal-profile.bak-{}.dconf",
        system::utc_timestamp("%Y%m%d%H%M%S")
    ));
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(&path, dump.stdout)?;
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

    const IMPORT: &str = "~/.config/alacritty/themes/osaka-jade.toml";

    #[test]
    fn alacritty_import_into_empty_config() {
        assert_eq!(
            alacritty_import("", IMPORT),
            format!("[general]\nimport = [\"{IMPORT}\"]\n\n")
        );
    }

    #[test]
    fn alacritty_import_joins_existing_list_and_section() {
        let with_list = alacritty_import("[general]\nimport = [\"a.toml\"]\n", IMPORT);
        assert_eq!(
            with_list,
            format!("[general]\nimport = [\"{IMPORT}\", \"a.toml\"]\n")
        );
        let empty_list = alacritty_import("import = []\n", IMPORT);
        assert_eq!(empty_list, format!("import = [\"{IMPORT}\"]\n"));
        let section_only = alacritty_import("[general]\nlive_config_reload = true\n", IMPORT);
        assert_eq!(
            section_only,
            format!("[general]\nimport = [\"{IMPORT}\"]\nlive_config_reload = true\n")
        );
        assert_eq!(alacritty_import(&section_only, IMPORT), section_only);
    }

    #[test]
    fn ghostty_theme_line_is_replaced_or_added() {
        assert_eq!(
            set_assignment("font-size = 12\ntheme = nord\n", "theme", "osaka-jade"),
            "font-size = 12\ntheme = osaka-jade\n"
        );
        assert_eq!(
            set_assignment("font-size = 12\n", "theme", "osaka-jade"),
            "font-size = 12\ntheme = osaka-jade\n"
        );
    }

    #[test]
    fn ini_editing_keeps_other_sections() {
        let text = "[General]\nName=Main\n\n[Appearance]\nFont=Mono\n";
        let edited = set_ini(text, "Appearance", "ColorScheme", "OsakaJade");
        assert_eq!(
            edited,
            "[General]\nName=Main\n\n[Appearance]\nColorScheme=OsakaJade\nFont=Mono\n"
        );
        assert_eq!(
            set_ini(&edited, "Appearance", "ColorScheme", "Other"),
            edited.replace("OsakaJade", "Other")
        );
        assert_eq!(
            set_ini("", "Appearance", "ColorScheme", "X"),
            "[Appearance]\nColorScheme=X\n"
        );
        assert_eq!(ini_value(text, "General", "Name").as_deref(), Some("Main"));
    }

    #[test]
    fn konsole_scheme_uses_rgb_triples() {
        let scheme = konsole_scheme(&OSAKA_JADE);
        assert!(scheme.contains("[Background]\nColor=17,28,24\n"));
        assert!(scheme.contains("[Color6]\nColor=45,213,183\n"));
    }

    #[test]
    fn gnome_palette_has_sixteen_entries() {
        let settings = gnome_settings(&OSAKA_JADE);
        let palette = &settings.iter().find(|(key, _)| key == "palette").unwrap().1;
        assert_eq!(palette.matches('#').count(), 16);
    }
}
