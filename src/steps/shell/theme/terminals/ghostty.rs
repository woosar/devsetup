use std::path::{Path, PathBuf};

use anyhow::Result;

use crate::options::palette::Palette;
use crate::steps::shell::theme::terminals::config_files::read;

pub fn ghostty_files(home: &Path, palette: &Palette) -> Result<Vec<(PathBuf, String)>> {
    let dir = home.join(".config/ghostty");
    let config = ["config.ghostty", "config"]
        .iter()
        .map(|name| dir.join(name))
        .find(|path| path.is_file())
        .unwrap_or_else(|| dir.join("config"));
    let theme = dir.join("themes").join(palette.slug());
    let config_text = set_assignment(&read(&config), "theme", palette.slug());
    Ok(vec![(theme, ghostty_theme(palette)), (config, config_text)])
}

#[must_use]
fn ghostty_theme(palette: &Palette) -> String {
    let entries: String = palette
        .ansi()
        .iter()
        .enumerate()
        .map(|(index, color)| format!("palette = {index}={color}\n"))
        .collect();
    format!(
        "# {} — written by devsetup\nbackground = {}\nforeground = {}\ncursor-color = {}\nselection-background = {}\nselection-foreground = {}\n{entries}",
        palette.name(),
        palette.background(),
        palette.foreground(),
        palette.cursor(),
        palette.selection_background(),
        palette.selection_foreground()
    )
}

/// Sets `key = value` in a flat `key = value` config, replacing the first such line.
#[must_use]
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

#[cfg(test)]
mod tests {
    use super::*;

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
}
