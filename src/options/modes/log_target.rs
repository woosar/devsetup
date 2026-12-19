use std::path::PathBuf;

/// Where the full log of a run goes.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum LogTarget {
    #[default]
    DefaultDir,
    Dir(PathBuf),
    Off,
}
