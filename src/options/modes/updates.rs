/// What happens to tools that are installed already.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Updates {
    #[default]
    Install,
    /// Leave them alone and only install what is missing.
    Skip,
}
