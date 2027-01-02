use devsetup::Palette;
use serde::Serialize;

/// A theme devsetup can give the terminals, with the colours to draw it.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TerminalTheme {
    /// The choice of the `--theme` option.
    slug: &'static str,
    name: &'static str,
    background: &'static str,
    foreground: &'static str,
    cursor: &'static str,
    ansi: [&'static str; 16],
}

impl From<&Palette> for TerminalTheme {
    fn from(palette: &Palette) -> Self {
        Self {
            slug: palette.slug(),
            name: palette.name(),
            background: palette.background(),
            foreground: palette.foreground(),
            cursor: palette.cursor(),
            ansi: palette.ansi(),
        }
    }
}
