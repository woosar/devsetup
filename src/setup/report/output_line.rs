use crate::output::LineKind;
use crate::setup::tone::Tone;

/// One line a step printed, kept for the screen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutputLine {
    kind: LineKind,
    text: String,
}

impl OutputLine {
    #[must_use]
    pub fn new(kind: LineKind, text: String) -> Self {
        Self { kind, text }
    }

    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }

    #[must_use]
    pub fn is_failure(&self) -> bool {
        self.kind == LineKind::Fail
    }

    /// Whether it says what a dry run would do.
    #[must_use]
    pub fn is_action(&self) -> bool {
        self.kind == LineKind::Act
    }

    /// The marker shown in front of the text and its tone, as the console prints it.
    #[must_use]
    pub fn marker(&self) -> (&'static str, Tone) {
        match self.kind {
            LineKind::Ok => ("[ OK ] ", Tone::Ok),
            LineKind::Act => ("[ >> ] ", Tone::Update),
            LineKind::Warn => ("[WARN] ", Tone::Update),
            LineKind::Fail => ("[FAIL] ", Tone::Fail),
            LineKind::Skip => ("[SKIP] ", Tone::Dim),
            LineKind::Phase => ("> ", Tone::Dim),
            LineKind::Output => ("  │ ", Tone::Dim),
            LineKind::Info => ("", Tone::Plain),
        }
    }

    #[must_use]
    pub fn text_tone(&self) -> Tone {
        match self.kind {
            LineKind::Phase | LineKind::Output => Tone::Dim,
            LineKind::Warn => Tone::Update,
            LineKind::Ok | LineKind::Act | LineKind::Fail | LineKind::Skip | LineKind::Info => {
                Tone::Plain
            }
        }
    }
}
