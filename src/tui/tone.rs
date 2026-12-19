use ratatui::style::Color;

pub const BG: Color = Color::Rgb(0x11, 0x1c, 0x18);
pub const FG: Color = Color::Rgb(0xc1, 0xc4, 0x97);
pub const DIM: Color = Color::Rgb(0x7d, 0x97, 0x87);
pub const BORDER: Color = Color::Rgb(0x2f, 0x4a, 0x3d);
pub const ACCENT: Color = Color::Rgb(0x2d, 0xd5, 0xb7);
pub const GREEN: Color = Color::Rgb(0x63, 0xb0, 0x7a);
pub const YELLOW: Color = Color::Rgb(0xe5, 0xc7, 0x36);
pub const RED: Color = Color::Rgb(0xff, 0x7a, 0x6e);
pub const SELECTED_BG: Color = Color::Rgb(0x1e, 0x3a, 0x30);
pub const FAILED_BG: Color = Color::Rgb(0x3a, 0x1e, 0x1c);

/// What a value means to the reader; every screen colours by tone, never by raw status.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Plain,
    Ok,
    Changed,
    Update,
    Install,
    Fail,
    Dim,
    Running,
}

impl Tone {
    #[must_use]
    pub fn color(self) -> Color {
        match self {
            Tone::Plain => FG,
            Tone::Ok | Tone::Changed => GREEN,
            Tone::Update => YELLOW,
            Tone::Install | Tone::Running => ACCENT,
            Tone::Fail => RED,
            Tone::Dim => DIM,
        }
    }

    /// The more alarming of two tones, for a step that holds several results.
    #[must_use]
    pub fn worst(self, other: Tone) -> Tone {
        if other.rank() > self.rank() {
            other
        } else {
            self
        }
    }

    #[must_use]
    fn rank(self) -> u8 {
        match self {
            Tone::Dim => 0,
            Tone::Plain => 1,
            Tone::Ok => 2,
            Tone::Changed => 3,
            Tone::Install => 4,
            Tone::Update => 5,
            Tone::Running => 6,
            Tone::Fail => 7,
        }
    }
}
