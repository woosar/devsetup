use crate::output::Status;

/// One tool's outcome: a row of the summary table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Record {
    tool: String,
    status: Status,
    version: String,
    detail: String,
}

impl Record {
    #[must_use]
    pub fn new(tool: &str, status: Status, version: &str, detail: &str) -> Self {
        Self {
            tool: tool.into(),
            status,
            version: version.into(),
            detail: detail.into(),
        }
    }

    #[must_use]
    pub fn tool(&self) -> &str {
        &self.tool
    }

    #[must_use]
    pub fn status(&self) -> Status {
        self.status
    }

    /// Empty when the step does not know it.
    #[must_use]
    pub fn version(&self) -> &str {
        &self.version
    }

    #[must_use]
    pub fn detail(&self) -> &str {
        &self.detail
    }
}
