use crate::output::Record;

/// Which results the summary shows.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Filter {
    #[default]
    All,
    Changed,
    Failed,
}

impl Filter {
    #[must_use]
    pub fn next(self) -> Self {
        match self {
            Self::All => Self::Changed,
            Self::Changed => Self::Failed,
            Self::Failed => Self::All,
        }
    }

    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::All => "all",
            Self::Changed => "changed",
            Self::Failed => "failed",
        }
    }

    #[must_use]
    pub fn keeps(self, record: &Record) -> bool {
        match self {
            Self::All => true,
            Self::Changed => record.status().changes(),
            Self::Failed => record.failed(),
        }
    }
}
