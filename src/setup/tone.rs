/// What a value means to the reader; every interface colours by it, never by raw status.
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
