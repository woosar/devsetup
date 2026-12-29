use crate::setup::options::text_kind::TextKind;

/// An option's value, together with what it can be changed to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OptionValue {
    /// Passed when it differs from its default; `--no-aspire` is a flag whose label on the
    /// screen reads "Aspire CLI", on by default.
    Flag { default: Switch, now: Switch },
    /// Any text, passed when it differs from its default.
    Text {
        kind: TextKind,
        default: &'static str,
        now: String,
    },
    /// One of a fixed list. It starts on what the last run applied (else on the first one) and
    /// is passed when changed from that.
    Choice {
        choices: &'static [&'static str],
        start: &'static str,
        now: &'static str,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Switch {
    On,
    Off,
}

impl Switch {
    #[must_use]
    pub fn flipped(self) -> Self {
        match self {
            Self::On => Self::Off,
            Self::Off => Self::On,
        }
    }
}
