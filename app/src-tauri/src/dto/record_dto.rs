use devsetup::Record;
use serde::Serialize;

use crate::dto::tone_dto::ToneDto;

/// The outcome of one tool.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecordDto {
    tool: String,
    action: &'static str,
    tone: ToneDto,
    installed: String,
    latest: String,
    /// Everything the step said about it, except a target version.
    note: String,
}

impl From<&Record> for RecordDto {
    fn from(record: &Record) -> Self {
        Self {
            tool: record.tool().to_string(),
            action: record.status().action(),
            tone: record.tone().into(),
            installed: record.version().to_string(),
            latest: record.latest().to_string(),
            note: record.note().to_string(),
        }
    }
}
