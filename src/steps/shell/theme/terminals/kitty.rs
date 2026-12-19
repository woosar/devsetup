use std::path::{Path, PathBuf};

use anyhow::Result;

use crate::options::palette::Palette;
use crate::steps::shell::theme::terminals::config_files::read;

pub fn kitty_files(home: &Path, palette: &Palette) -> Result<Vec<(PathBuf, String)>> {
    let dir = home.join(".config/kitty");
    let theme_name = format!("{}.conf", palette.slug());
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

#[must_use]
fn kitty_theme(palette: &Palette) -> String {
    let entries: String = palette
        .ansi()
        .iter()
        .enumerate()
        .map(|(index, color)| format!("color{index} {color}\n"))
        .collect();
    format!(
        "# {} — written by devsetup\nforeground {}\nbackground {}\ncursor {}\ncursor_text_color {}\nselection_foreground {}\nselection_background {}\n{entries}",
        palette.name(),
        palette.foreground(),
        palette.background(),
        palette.cursor(),
        palette.background(),
        palette.selection_foreground(),
        palette.selection_background()
    )
}
