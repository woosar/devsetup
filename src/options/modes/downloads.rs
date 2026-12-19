/// When downloaded tools and generated files are replaced.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Downloads {
    #[default]
    WhenOutdated,
    /// Even when they are current.
    Always,
}
