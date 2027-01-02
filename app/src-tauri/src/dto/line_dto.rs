use devsetup::OutputLine;
use serde::Serialize;

use crate::dto::tone_dto::ToneDto;

/// A line a step printed.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LineDto {
    marker: &'static str,
    marker_tone: ToneDto,
    text: String,
    tone: ToneDto,
}

impl From<&OutputLine> for LineDto {
    fn from(line: &OutputLine) -> Self {
        let (marker, marker_tone) = line.marker();
        Self {
            marker: marker.trim(),
            marker_tone: marker_tone.into(),
            text: line.text().to_string(),
            tone: line.text_tone().into(),
        }
    }
}
