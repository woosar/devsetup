/// Where the check of the steps stands.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum CheckState {
    /// No check has run since the steps were listed or the last run changed things.
    #[default]
    NotChecked,
    Checking,
    Done,
    Failed(String),
}

/// Whether the check still fits the options.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Freshness {
    #[default]
    Current,
    OptionsChanged,
}
