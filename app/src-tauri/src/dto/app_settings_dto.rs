use serde::{Deserialize, Serialize};

use crate::tracking::CheckInterval;

/// The settings of the app itself, as opposed to the options of a run.
#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppSettingsDto {
    check_interval: &'static str,
    autostart: AutostartDto,
}

/// Whether the app starts hidden at the sign-in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AutostartDto {
    On,
    Off,
}

impl AppSettingsDto {
    #[must_use]
    pub fn new(interval: CheckInterval, autostart: AutostartDto) -> Self {
        Self {
            check_interval: interval.id(),
            autostart,
        }
    }
}
