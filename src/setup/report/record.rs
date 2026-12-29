use crate::output::{Record, Status};
use crate::setup::tone::Tone;

const TARGET_VERSION_PREFIX: &str = "-> ";

impl Status {
    /// Plain-language action, as the plan screen phrases it.
    #[must_use]
    pub fn action(self) -> &'static str {
        match self {
            Status::Installed => "installed",
            Status::Updated => "updated",
            Status::UpToDate => "up to date",
            Status::Skipped => "skipped",
            Status::WouldInstall => "install",
            Status::WouldUpdate => "update",
            Status::Failed => "error",
        }
    }

    #[must_use]
    pub fn tone(self) -> Tone {
        match self {
            Status::Installed | Status::Updated => Tone::Changed,
            Status::UpToDate => Tone::Ok,
            Status::Skipped => Tone::Dim,
            Status::WouldInstall => Tone::Install,
            Status::WouldUpdate => Tone::Update,
            Status::Failed => Tone::Fail,
        }
    }

    #[must_use]
    pub fn changes(self) -> bool {
        matches!(
            self,
            Status::Installed | Status::Updated | Status::WouldInstall | Status::WouldUpdate
        )
    }
}

impl Record {
    #[must_use]
    pub fn tone(&self) -> Tone {
        self.status().tone()
    }

    #[must_use]
    pub fn failed(&self) -> bool {
        self.status() == Status::Failed
    }

    /// The version an update or install would bring, when the step names it.
    #[must_use]
    fn target_version(&self) -> Option<&str> {
        self.detail().strip_prefix(TARGET_VERSION_PREFIX)
    }

    /// The version that is current after this result: the target if one is named.
    #[must_use]
    pub fn latest(&self) -> &str {
        match (self.target_version(), self.status()) {
            (Some(target), _) => target,
            (None, Status::UpToDate | Status::Installed | Status::Updated) => self.version(),
            (
                None,
                Status::Skipped | Status::WouldInstall | Status::WouldUpdate | Status::Failed,
            ) => "",
        }
    }

    /// The version a results table shows: the latest when known, else the installed one.
    #[must_use]
    pub fn shown_version(&self) -> &str {
        if self.latest().is_empty() {
            self.version()
        } else {
            self.latest()
        }
    }

    /// The detail unless it only repeats the target version.
    #[must_use]
    pub fn note(&self) -> &str {
        if self.target_version().is_some() {
            ""
        } else {
            self.detail()
        }
    }

    #[must_use]
    pub fn needs_reboot(&self) -> bool {
        self.detail().contains("reboot")
    }

    #[must_use]
    pub fn needs_new_shell(&self) -> bool {
        ["restart terminal", "reboot"]
            .iter()
            .any(|hint| self.detail().contains(hint))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(status: Status, version: &str, detail: &str) -> Record {
        Record::new("helm", status, version, detail)
    }

    #[test]
    fn reads_target_version() {
        let update = record(Status::WouldUpdate, "v4.3.0", "-> v4.3.1");
        assert_eq!(update.latest(), "v4.3.1");
        assert_eq!(update.note(), "");
    }

    #[test]
    fn current_version_is_latest_when_up_to_date() {
        let current = record(Status::UpToDate, "2.43.0", "");
        assert_eq!(current.shown_version(), "2.43.0");
        assert_eq!(record(Status::WouldInstall, "", "").shown_version(), "");
    }

    #[test]
    fn spots_reboot_hints() {
        assert!(record(Status::Installed, "", "reboot required").needs_reboot());
        assert!(record(Status::Installed, "", "restart terminal for PATH").needs_new_shell());
    }
}
