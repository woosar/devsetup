use serde::Serialize;

/// What came of asking for a run.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum RunStart {
    Started,
    /// It starts once the user gave the password for sudo.
    PasswordNeeded,
}
