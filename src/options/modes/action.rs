/// What devsetup was started for.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Action {
    #[default]
    Run,
    /// Show the steps and exit.
    List,
}
