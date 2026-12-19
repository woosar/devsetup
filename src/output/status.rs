#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Installed,
    Updated,
    UpToDate,
    Skipped,
    WouldInstall,
    WouldUpdate,
    Failed,
}

impl Status {
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Status::Installed => "Installed",
            Status::Updated => "Updated",
            Status::UpToDate => "UpToDate",
            Status::Skipped => "Skipped",
            Status::WouldInstall => "WouldInstall",
            Status::WouldUpdate => "WouldUpdate",
            Status::Failed => "Failed",
        }
    }
}
