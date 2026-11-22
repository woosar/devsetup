use crate::data_structures::{Record, Status};
use crate::tui::data_structures::Tone;

const TARGET_VERSION_PREFIX: &str = "-> ";

impl Status {
    /// Plain-language action, as the plan screen phrases it.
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

    pub fn changes(self) -> bool {
        matches!(
            self,
            Status::Installed | Status::Updated | Status::WouldInstall | Status::WouldUpdate
        )
    }
}

impl Record {
    pub fn tone(&self) -> Tone {
        self.status.tone()
    }

    /// The version an update or install would bring, when the step names it.
    fn target_version(&self) -> Option<&str> {
        self.detail.strip_prefix(TARGET_VERSION_PREFIX)
    }

    /// The version that is current after this result: the target if one is named.
    pub fn latest(&self) -> &str {
        match (self.target_version(), self.status) {
            (Some(target), _) => target,
            (None, Status::UpToDate | Status::Installed | Status::Updated) => &self.version,
            _ => "",
        }
    }

    /// The version a results table shows: the latest when known, else the installed one.
    pub fn shown_version(&self) -> &str {
        if self.latest().is_empty() {
            &self.version
        } else {
            self.latest()
        }
    }

    /// The detail unless it only repeats the target version.
    pub fn note(&self) -> &str {
        if self.target_version().is_some() {
            ""
        } else {
            &self.detail
        }
    }

    pub fn needs_reboot(&self) -> bool {
        self.detail.contains("reboot")
    }

    pub fn needs_new_shell(&self) -> bool {
        ["restart terminal", "reboot"]
            .iter()
            .any(|hint| self.detail.contains(hint))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(status: Status, version: &str, detail: &str) -> Record {
        Record {
            tool: "helm".into(),
            status,
            version: version.into(),
            detail: detail.into(),
        }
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
