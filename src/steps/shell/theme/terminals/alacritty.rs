use std::path::{Path, PathBuf};

use anyhow::Result;

use crate::options::palette::{ANSI_NAMES, Palette};
use crate::steps::shell::theme::terminals::config_files::read;

pub fn alacritty_files(home: &Path, palette: &Palette) -> Result<Vec<(PathBuf, String)>> {
    let dir = home.join(".config/alacritty");
    let theme = dir.join("themes").join(format!("{}.toml", palette.slug()));
    let config = dir.join("alacritty.toml");
    let import = format!("~/.config/alacritty/themes/{}.toml", palette.slug());
    let config_text = alacritty_import(&read(&config), &import);
    Ok(vec![
        (theme, alacritty_theme(palette)),
        (config, config_text),
    ])
}

#[must_use]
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
        palette.name(),
        palette.background(),
        palette.foreground(),
        palette.background(),
        palette.cursor(),
        palette.selection_foreground(),
        palette.selection_background(),
        group("normal", Palette::normal),
        group("bright", Palette::bright),
    )
}

/// Adds `import` to `[general] import = [...]`, the one place Alacritty reads theme files from.
#[must_use]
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

#[cfg(test)]
mod tests {
    use super::*;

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
}
