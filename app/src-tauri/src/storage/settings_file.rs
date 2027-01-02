use serde::{Deserialize, Serialize};

use crate::tracking::CheckInterval;

/// `app.json`. Autostart isn't in it, because the system keeps that itself.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingsFile {
    check_interval: String,
}

impl From<CheckInterval> for SettingsFile {
    fn from(interval: CheckInterval) -> Self {
        Self {
            check_interval: interval.id().into(),
        }
    }
}

impl From<SettingsFile> for CheckInterval {
    /// Anything unknown, such as a value of a later version, means the default.
    fn from(file: SettingsFile) -> Self {
        file.check_interval.parse().unwrap_or_default()
    }
}
