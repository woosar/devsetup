use crate::output::Status;

/// One tool's outcome: a row of the summary table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Record {
    pub tool: String,
    pub status: Status,
    pub version: String,
    pub detail: String,
}
