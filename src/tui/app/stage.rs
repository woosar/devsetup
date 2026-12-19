/// Where the guided setup stands, shown as the stepper in every header.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stage {
    Check,
    Choose,
    Install,
    Restart,
    Done,
}

impl Stage {
    /// In the order the setup goes through them.
    pub const ALL: [Self; 5] = [
        Self::Check,
        Self::Choose,
        Self::Install,
        Self::Restart,
        Self::Done,
    ];

    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Check => "Check",
            Self::Choose => "Choose",
            Self::Install => "Install",
            Self::Restart => "Restart",
            Self::Done => "Done",
        }
    }
}
