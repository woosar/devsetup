use std::time::{SystemTime, UNIX_EPOCH};

use serde::Serialize;

use crate::tracking::{Activity, Overview, Standing, ToolStatus};

/// What the popup of the tray icon shows.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OverviewDto {
    /// Seconds since 1970, in UTC.
    checked_at: Option<u64>,
    activity: ActivityDto,
    /// How many Update would update.
    updates: usize,
    tools: Vec<ToolDto>,
}

#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
enum ActivityDto {
    Idle,
    Checking,
    Running,
}

#[derive(Debug, Clone, Serialize)]
struct ToolDto {
    step: &'static str,
    tool: String,
    installed: String,
    latest: String,
    standing: StandingDto,
}

#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
enum StandingDto {
    Current,
    Outdated,
    Missing,
    Unclear,
}

impl From<&Overview> for OverviewDto {
    fn from(overview: &Overview) -> Self {
        Self {
            checked_at: overview.checked_at().and_then(seconds),
            activity: overview.activity().into(),
            updates: overview.updates().len(),
            tools: overview.tools().iter().map(ToolDto::from).collect(),
        }
    }
}

fn seconds(at: SystemTime) -> Option<u64> {
    at.duration_since(UNIX_EPOCH)
        .ok()
        .map(|since| since.as_secs())
}

impl From<Activity> for ActivityDto {
    fn from(activity: Activity) -> Self {
        match activity {
            Activity::Idle => Self::Idle,
            Activity::Checking => Self::Checking,
            Activity::Running => Self::Running,
        }
    }
}

impl From<&ToolStatus> for ToolDto {
    fn from(status: &ToolStatus) -> Self {
        Self {
            step: status.step().id(),
            tool: status.tool().into(),
            installed: status.installed().into(),
            latest: status.latest().into(),
            standing: status.standing().into(),
        }
    }
}

impl From<Standing> for StandingDto {
    fn from(standing: Standing) -> Self {
        match standing {
            Standing::Current => Self::Current,
            Standing::Outdated => Self::Outdated,
            Standing::Missing => Self::Missing,
            Standing::Unclear => Self::Unclear,
        }
    }
}
