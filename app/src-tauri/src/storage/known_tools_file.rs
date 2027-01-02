use std::time::{Duration, SystemTime, UNIX_EPOCH};

use devsetup::Step;
use serde::{Deserialize, Serialize};

use crate::tracking::{Announced, AnnouncedUpdate, KnownTools, Standing, ToolStatus};

/// `last-check.json`: what the tray shows before the first check of a start, and which updates
/// the user already heard of.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KnownToolsFile {
    /// Seconds since 1970, in UTC.
    checked_at: Option<u64>,
    tools: Vec<ToolEntry>,
    announced: Vec<AnnouncedEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct ToolEntry {
    step: String,
    tool: String,
    installed: String,
    latest: String,
    standing: StandingEntry,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
enum StandingEntry {
    Current,
    Outdated,
    Missing,
    Unclear,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct AnnouncedEntry {
    tool: String,
    version: String,
}

impl From<&KnownTools> for KnownToolsFile {
    fn from(known: &KnownTools) -> Self {
        Self {
            checked_at: known
                .checked_at()
                .and_then(|at| at.duration_since(UNIX_EPOCH).ok())
                .map(|since| since.as_secs()),
            tools: known.tools().iter().map(ToolEntry::from).collect(),
            announced: known.announced().iter().map(AnnouncedEntry::from).collect(),
        }
    }
}

impl From<KnownToolsFile> for KnownTools {
    /// Leaves out tools of steps that this version doesn't have.
    fn from(file: KnownToolsFile) -> Self {
        let checked_at = file
            .checked_at
            .and_then(|seconds| SystemTime::checked_add(&UNIX_EPOCH, Duration::from_secs(seconds)));
        let tools = file
            .tools
            .into_iter()
            .filter_map(ToolEntry::into_status)
            .collect();
        let announced: Announced = file
            .announced
            .into_iter()
            .map(|entry| AnnouncedUpdate::new(entry.tool, entry.version))
            .collect();
        Self::new(checked_at, tools, announced)
    }
}

impl From<&ToolStatus> for ToolEntry {
    fn from(status: &ToolStatus) -> Self {
        Self {
            step: status.step().id().into(),
            tool: status.tool().into(),
            installed: status.installed().into(),
            latest: status.latest().into(),
            standing: status.standing().into(),
        }
    }
}

impl ToolEntry {
    #[must_use]
    fn into_status(self) -> Option<ToolStatus> {
        let step: Step = self.step.parse().ok()?;
        Some(ToolStatus::new(
            step,
            self.tool,
            self.installed,
            self.latest,
            self.standing.into(),
        ))
    }
}

impl From<Standing> for StandingEntry {
    fn from(standing: Standing) -> Self {
        match standing {
            Standing::Current => Self::Current,
            Standing::Outdated => Self::Outdated,
            Standing::Missing => Self::Missing,
            Standing::Unclear => Self::Unclear,
        }
    }
}

impl From<StandingEntry> for Standing {
    fn from(entry: StandingEntry) -> Self {
        match entry {
            StandingEntry::Current => Self::Current,
            StandingEntry::Outdated => Self::Outdated,
            StandingEntry::Missing => Self::Missing,
            StandingEntry::Unclear => Self::Unclear,
        }
    }
}

impl From<&AnnouncedUpdate> for AnnouncedEntry {
    fn from(update: &AnnouncedUpdate) -> Self {
        Self {
            tool: update.tool().into(),
            version: update.version().into(),
        }
    }
}
