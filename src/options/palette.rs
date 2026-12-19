use crate::system::Environment;

/// A terminal colour scheme: the 16 ANSI colours in ANSI order (black, red, green, yellow,
/// blue, magenta, cyan, white, then the bright eight) plus the colours around them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Palette {
    name: &'static str,
    /// File-name form of `name`, e.g. `osaka-jade`.
    slug: &'static str,
    background: &'static str,
    foreground: &'static str,
    cursor: &'static str,
    selection_background: &'static str,
    selection_foreground: &'static str,
    ansi: [&'static str; 16],
}

/// Omarchy's osaka-jade `colors.toml`, mapped the way Omarchy's terminal templates map it:
/// black is the background, white the foreground, bright white `bright_foreground`.
pub const OSAKA_JADE: Palette = Palette {
    name: "Osaka Jade",
    slug: "osaka-jade",
    background: "#111C18",
    foreground: "#C1C497",
    cursor: "#F7E8B2",
    selection_background: "#32473B",
    selection_foreground: "#C1C497",
    ansi: [
        "#111C18", "#FF5345", "#549E6A", "#459451", "#509475", "#D2689C", "#2DD5B7",
        "#C1C497", //
        "#53685B", "#DB9F9C", "#63B07A", "#E5C736", "#ACD4CF", "#75BBB3", "#8CD3CB", "#F7E8B2",
    ],
};

/// Tokyo Night (folke's terminal extras).
pub const TOKYO_NIGHT: Palette = Palette {
    name: "Tokyo Night",
    slug: "tokyo-night",
    background: "#1A1B26",
    foreground: "#C0CAF5",
    cursor: "#C0CAF5",
    selection_background: "#283457",
    selection_foreground: "#C0CAF5",
    ansi: [
        "#15161E", "#F7768E", "#9ECE6A", "#E0AF68", "#7AA2F7", "#BB9AF7", "#7DCFFF",
        "#A9B1D6", //
        "#414868", "#F7768E", "#9ECE6A", "#E0AF68", "#7AA2F7", "#BB9AF7", "#7DCFFF", "#C0CAF5",
    ],
};

/// Catppuccin Mocha (the official terminal port).
pub const CATPPUCCIN: Palette = Palette {
    name: "Catppuccin",
    slug: "catppuccin",
    background: "#1E1E2E",
    foreground: "#CDD6F4",
    cursor: "#F5E0DC",
    selection_background: "#585B70",
    selection_foreground: "#CDD6F4",
    ansi: [
        "#45475A", "#F38BA8", "#A6E3A1", "#F9E2AF", "#89B4FA", "#F5C2E7", "#94E2D5",
        "#BAC2DE", //
        "#585B70", "#F38BA8", "#A6E3A1", "#F9E2AF", "#89B4FA", "#F5C2E7", "#94E2D5", "#A6ADC8",
    ],
};

/// Gruvbox Dark, medium contrast.
pub const GRUVBOX: Palette = Palette {
    name: "Gruvbox",
    slug: "gruvbox",
    background: "#282828",
    foreground: "#EBDBB2",
    cursor: "#EBDBB2",
    selection_background: "#665C54",
    selection_foreground: "#EBDBB2",
    ansi: [
        "#282828", "#CC241D", "#98971A", "#D79921", "#458588", "#B16286", "#689D6A",
        "#A89984", //
        "#928374", "#FB4934", "#B8BB26", "#FABD2F", "#83A598", "#D3869B", "#8EC07C", "#EBDBB2",
    ],
};

/// Nord.
pub const NORD: Palette = Palette {
    name: "Nord",
    slug: "nord",
    background: "#2E3440",
    foreground: "#D8DEE9",
    cursor: "#D8DEE9",
    selection_background: "#434C5E",
    selection_foreground: "#D8DEE9",
    ansi: [
        "#3B4252", "#BF616A", "#A3BE8C", "#EBCB8B", "#81A1C1", "#B48EAD", "#88C0D0",
        "#E5E9F0", //
        "#4C566A", "#BF616A", "#A3BE8C", "#EBCB8B", "#81A1C1", "#B48EAD", "#8FBCBB", "#ECEFF4",
    ],
};

/// Rosé Pine (main).
pub const ROSE_PINE: Palette = Palette {
    name: "Rose Pine",
    slug: "rose-pine",
    background: "#191724",
    foreground: "#E0DEF4",
    cursor: "#E0DEF4",
    selection_background: "#403D52",
    selection_foreground: "#E0DEF4",
    ansi: [
        "#26233A", "#EB6F92", "#31748F", "#F6C177", "#9CCFD8", "#C4A7E7", "#EBBCBA",
        "#E0DEF4", //
        "#6E6A86", "#EB6F92", "#31748F", "#F6C177", "#9CCFD8", "#C4A7E7", "#EBBCBA", "#E0DEF4",
    ],
};

/// Every theme devsetup can apply, the default first.
pub const PALETTES: [&Palette; 6] = [
    &OSAKA_JADE,
    &TOKYO_NIGHT,
    &CATPPUCCIN,
    &GRUVBOX,
    &NORD,
    &ROSE_PINE,
];

/// The theme slugs in `PALETTES` order, for `--theme` and the plan screen.
pub const SLUGS: [&str; 6] = [
    OSAKA_JADE.slug,
    TOKYO_NIGHT.slug,
    CATPPUCCIN.slug,
    GRUVBOX.slug,
    NORD.slug,
    ROSE_PINE.slug,
];

/// The theme with this slug, matched case-insensitively.
#[must_use]
pub fn find(slug: &str) -> Option<&'static Palette> {
    PALETTES
        .into_iter()
        .find(|palette| palette.slug.eq_ignore_ascii_case(slug.trim()))
}

/// The theme the last run applied (`~/.config/devsetup/theme`), when devsetup still knows it.
pub fn saved(env: &Environment) -> Option<&'static Palette> {
    find(&std::fs::read_to_string(env.state_dir()?.join(SAVED_FILE)).ok()?)
}

/// File in `Environment::state_dir` that remembers the applied theme's slug.
pub const SAVED_FILE: &str = "theme";

/// ANSI colour names in palette order, as most terminal configs spell them.
pub const ANSI_NAMES: [&str; 8] = [
    "black", "red", "green", "yellow", "blue", "magenta", "cyan", "white",
];

/// The Windows console orders its table by bit value (blue = 1, green = 2, red = 4), not by
/// ANSI number: console slot `i` holds ANSI colour `CONSOLE_ORDER[i]`.
const CONSOLE_ORDER: [usize; 16] = [0, 4, 2, 6, 1, 5, 3, 7, 8, 12, 10, 14, 9, 13, 11, 15];

impl Palette {
    #[must_use]
    pub fn name(&self) -> &'static str {
        self.name
    }

    /// File-name form of `name`, e.g. `osaka-jade`.
    #[must_use]
    pub fn slug(&self) -> &'static str {
        self.slug
    }

    #[must_use]
    pub fn background(&self) -> &'static str {
        self.background
    }

    #[must_use]
    pub fn foreground(&self) -> &'static str {
        self.foreground
    }

    #[must_use]
    pub fn cursor(&self) -> &'static str {
        self.cursor
    }

    #[must_use]
    pub fn selection_background(&self) -> &'static str {
        self.selection_background
    }

    #[must_use]
    pub fn selection_foreground(&self) -> &'static str {
        self.selection_foreground
    }

    /// The 16 ANSI colours in order.
    #[must_use]
    pub fn ansi(&self) -> [&'static str; 16] {
        self.ansi
    }

    #[must_use]
    pub fn normal(&self, index: usize) -> &'static str {
        self.ansi[index]
    }

    #[must_use]
    pub fn bright(&self, index: usize) -> &'static str {
        self.ansi[index + 8]
    }

    /// OSC escape sequences that recolour the terminal they are printed to, whatever the
    /// emulator: the 16 ANSI colours (OSC 4), foreground (10), background (11), cursor (12).
    /// `esc` and `bel` are how the target script spells ESC and BEL.
    #[must_use]
    pub fn osc(&self, esc: &str, bel: &str) -> String {
        let indexed = self
            .ansi
            .iter()
            .enumerate()
            .map(|(index, hex)| format!("4;{index};{}", xrgb(hex)));
        let special = [
            (10, self.foreground),
            (11, self.background),
            (12, self.cursor),
        ]
        .map(|(code, hex)| format!("{code};{}", xrgb(hex)));
        indexed
            .chain(special)
            .map(|body| format!("{esc}]{body}{bel}"))
            .collect()
    }

    /// The 16 colours as the Windows console `ColorTable00..15` registry values.
    #[must_use]
    pub fn console_table(&self) -> [u32; 16] {
        CONSOLE_ORDER.map(|ansi| console_dword(self.ansi[ansi]))
    }
}

/// `#RRGGBB` as (r, g, b).
#[must_use]
pub fn rgb(hex: &str) -> (u8, u8, u8) {
    let channel = |range: std::ops::Range<usize>| {
        u8::from_str_radix(hex.trim_start_matches('#').get(range).unwrap_or("0"), 16).unwrap_or(0)
    };
    (channel(0..2), channel(2..4), channel(4..6))
}

/// `#RRGGBB` as X11's `rgb:rr/gg/bb`, the colour form every OSC-capable terminal reads.
#[must_use]
fn xrgb(hex: &str) -> String {
    let (r, g, b) = rgb(hex);
    format!("rgb:{r:02x}/{g:02x}/{b:02x}")
}

/// `#RRGGBB` as the console's `0x00BBGGRR`.
#[must_use]
fn console_dword(hex: &str) -> u32 {
    let (r, g, b) = rgb(hex);
    u32::from(b) << 16 | u32::from(g) << 8 | u32::from(r)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_hex() {
        assert_eq!(rgb("#2DD5B7"), (0x2d, 0xd5, 0xb7));
    }

    #[test]
    fn console_table_swaps_red_and_blue_slots() {
        let table = OSAKA_JADE.console_table();
        assert_eq!(table[1], console_dword(OSAKA_JADE.normal(4)));
        assert_eq!(table[4], console_dword(OSAKA_JADE.normal(1)));
        assert_eq!(table[0], 0x00181C11);
    }

    #[test]
    fn osc_sets_all_colours() {
        let osc = OSAKA_JADE.osc("E", "B");
        assert!(osc.starts_with("E]4;0;rgb:11/1c/18B"));
        assert!(osc.contains("E]4;15;rgb:f7/e8/b2B") && osc.ends_with("E]12;rgb:f7/e8/b2B"));
        assert_eq!(osc.matches("E]").count(), 19);
    }

    #[test]
    fn every_slug_finds_its_palette() {
        assert!(
            SLUGS
                .iter()
                .zip(PALETTES)
                .all(|(slug, palette)| find(slug).is_some_and(|found| found.name == palette.name))
        );
        assert_eq!(find("Nord").map(|palette| palette.slug), Some("nord"));
        assert!(find("solarized").is_none());
    }
}
