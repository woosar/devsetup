use devsetup::{Plan, StepChoice, StepInfo, StepReport, Track};
use serde::Serialize;

use crate::dto::record_dto::RecordDto;
use crate::dto::step_group::StepGroup;
use crate::dto::tone_dto::ToneDto;

/// A step as the plan shows it.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StepDto {
    id: &'static str,
    label: String,
    group: StepGroup,
    choice: ChoiceOfStep,
    /// `None` if the step only has stable releases.
    track: Option<TrackDto>,
    installed: String,
    latest: String,
    action: String,
    tone: ToneDto,
    records: Vec<RecordDto>,
}

#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
enum ChoiceOfStep {
    Selected,
    Deselected,
    /// The options leave it out.
    Off,
}

#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
enum TrackDto {
    Stable,
    Prerelease,
}

impl StepDto {
    #[must_use]
    pub fn new(plan: &Plan, step: &StepInfo) -> Self {
        let row = plan.row(step);
        Self {
            id: step.id().id(),
            label: step.label().to_string(),
            group: step.id().into(),
            choice: match plan.choice(step) {
                StepChoice::Selected => ChoiceOfStep::Selected,
                StepChoice::Deselected => ChoiceOfStep::Deselected,
                StepChoice::Off => ChoiceOfStep::Off,
            },
            track: step.offers_prerelease().then(|| match plan.track(step) {
                Track::Stable => TrackDto::Stable,
                Track::Prerelease => TrackDto::Prerelease,
            }),
            installed: row.installed().to_string(),
            latest: row.latest().to_string(),
            action: row.action().to_string(),
            tone: row.tone().into(),
            records: plan
                .report(step)
                .map(StepReport::records)
                .unwrap_or_default()
                .iter()
                .map(RecordDto::from)
                .collect(),
        }
    }
}
