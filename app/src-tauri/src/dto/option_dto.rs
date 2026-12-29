use devsetup::{OptionValue, RunOption, Step, Switch};
use serde::Serialize;

use crate::dto::value_dto::ValueDto;
use crate::workspace::OptionPlace;

/// An option the window offers.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OptionDto {
    /// How the command line spells it, which also names it here.
    id: &'static str,
    label: &'static str,
    /// The step it belongs to; `None` for an option of the whole run.
    step: Option<&'static str>,
    value: ValueDto,
}

impl OptionDto {
    /// `None` if this system has no use for it.
    #[must_use]
    pub fn new(option: &RunOption) -> Option<Self> {
        let step = match OptionPlace::of(option) {
            OptionPlace::Step(step) => Some(Step::id(step)),
            OptionPlace::RunSettings => None,
            OptionPlace::Hidden => return None,
        };
        Some(Self {
            id: option.spelling(),
            label: option.label(),
            step,
            value: option.value().into(),
        })
    }
}

impl From<&OptionValue> for ValueDto {
    fn from(value: &OptionValue) -> Self {
        match value {
            OptionValue::Flag { now, .. } => Self::Flag {
                on: *now == Switch::On,
            },
            OptionValue::Text { default, now, .. } => Self::Text {
                default,
                now: now.clone(),
            },
            OptionValue::Choice { choices, now, .. } => Self::Choice { choices, now },
        }
    }
}
