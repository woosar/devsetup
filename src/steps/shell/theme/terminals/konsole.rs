use std::path::{Path, PathBuf};

use anyhow::Result;

use crate::options::palette::{Palette, rgb};
use crate::steps::shell::theme::terminals::config_files::read;

const KONSOLE_PROFILE: &str = "devsetup.profile";

pub fn konsole_files(home: &Path, palette: &Palette) -> Result<Vec<(PathBuf, String)>> {
    let data = home.join(".local/share/konsole");
    let scheme_name = palette.name().replace(' ', "");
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

#[must_use]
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
        color("Background".into(), palette.background()),
        color("BackgroundIntense".into(), palette.background()),
        color("Foreground".into(), palette.foreground()),
        color("ForegroundIntense".into(), palette.cursor()),
        palette.name()
    )
}

#[must_use]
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
#[must_use]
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::options::palette::OSAKA_JADE;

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
}
