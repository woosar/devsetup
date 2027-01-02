use std::fmt;

use devsetup::{Record, Status, Step};

/// What is known about one tool.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolStatus {
    step: Step,
    tool: String,
    /// Empty if the step doesn't know it, as with config files.
    installed: String,
    /// Empty if the step doesn't name it.
    latest: String,
    standing: Standing,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Standing {
    Current,
    /// A run would update it.
    Outdated,
    Missing,
    /// The step failed or left it out, so nobody knows whether there is an update.
    Unclear,
}

impl ToolStatus {
    #[must_use]
    pub fn new(
        step: Step,
        tool: String,
        installed: String,
        latest: String,
        standing: Standing,
    ) -> Self {
        Self {
            step,
            tool,
            installed,
            latest,
            standing,
        }
    }

    #[must_use]
    pub fn from_record(step: Step, record: &Record) -> Self {
        let standing = match record.status() {
            Status::UpToDate | Status::Installed | Status::Updated => Standing::Current,
            Status::WouldUpdate => Standing::Outdated,
            Status::WouldInstall => Standing::Missing,
            Status::Skipped | Status::Failed => Standing::Unclear,
        };
        Self::new(
            step,
            record.tool().into(),
            record.version().into(),
            record.latest().into(),
            standing,
        )
    }

    #[must_use]
    pub fn step(&self) -> Step {
        self.step
    }

    #[must_use]
    pub fn tool(&self) -> &str {
        &self.tool
    }

    #[must_use]
    pub fn installed(&self) -> &str {
        &self.installed
    }

    #[must_use]
    pub fn latest(&self) -> &str {
        &self.latest
    }

    #[must_use]
    pub fn standing(&self) -> Standing {
        self.standing
    }

    /// Whether both are about the same tool, whatever its version.
    #[must_use]
    pub fn is_same_tool(&self, other: &Self) -> bool {
        self.step == other.step && self.tool == other.tool
    }
}

/// The tool with its version, and the newer one if there is one.
impl fmt::Display for ToolStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.tool)?;
        if !self.installed.is_empty() {
            write!(f, " {}", self.installed)?;
        }
        if self.standing == Standing::Outdated && !self.latest.is_empty() {
            write!(f, " → {}", self.latest)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shows_the_newer_version_only_for_an_update() {
        let shown = |status, version, detail| {
            let record = Record::new("Git", status, version, detail);
            ToolStatus::from_record(Step::Git, &record).to_string()
        };
        assert_eq!(
            shown(Status::WouldUpdate, "2.51.0", "-> 2.52.0"),
            "Git 2.51.0 → 2.52.0"
        );
        assert_eq!(shown(Status::UpToDate, "2.52.0", ""), "Git 2.52.0");
        assert_eq!(shown(Status::WouldUpdate, "", ""), "Git");
    }
}
