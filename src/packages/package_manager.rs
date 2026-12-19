use crate::system::{LinuxFamily, Os, Platform};

/// The system package manager. Package names are passed per call, since they differ
/// between managers (`Git.Git` vs `git`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PackageManager {
    Winget,
    Apt,
    Pacman,
}

impl PackageManager {
    #[must_use]
    pub fn for_platform(platform: &Platform) -> Self {
        match platform.os() {
            Os::Windows => Self::Winget,
            Os::Linux {
                family: LinuxFamily::Debian,
                ..
            } => Self::Apt,
            Os::Linux {
                family: LinuxFamily::Arch,
                ..
            } => Self::Pacman,
        }
    }

    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Winget => "winget",
            Self::Apt => "apt",
            Self::Pacman => "pacman",
        }
    }

    /// The command that brings system packages up to date, for advice in messages.
    #[must_use]
    pub fn upgrade_hint(self) -> &'static str {
        match self {
            Self::Winget => "winget upgrade --all",
            Self::Apt => "sudo apt-get update && sudo apt-get upgrade",
            Self::Pacman => "sudo pacman -Syu (or omarchy-update), or re-run with --system-upgrade",
        }
    }
}
