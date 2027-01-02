use serde::Serialize;

/// The value of an option, by the kind of control that changes it.
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum ValueDto {
    Flag {
        on: bool,
    },
    Text {
        default: &'static str,
        now: String,
    },
    Choice {
        choices: &'static [&'static str],
        now: &'static str,
    },
}
