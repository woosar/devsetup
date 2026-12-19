/// What the keys on the plan screen act on.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum Focus {
    #[default]
    Steps,
    Options,
    /// Typing a new text for the selected option.
    Editing(String),
}
