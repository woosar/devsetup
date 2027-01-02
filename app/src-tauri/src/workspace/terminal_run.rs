/// The run of the current plan in the app's terminal, whose steps the app doesn't see.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum TerminalRun {
    /// None since the last check.
    #[default]
    None,
    Live,
    /// It may have changed what the last check found.
    Ended,
}
