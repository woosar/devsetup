use crate::system::{LinuxFamily, Platform};

/// The system package manager. Package names are passed per call, since they differ
/// between managers (`Git.Git` vs `git`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PackageManager {
    Winget,
    Apt,
    Pacman,
}

impl PackageManager {
    pub fn for_platform(platform: &Platform) -> Self {
        match platform.linux_family {
            None => Self::Winget,
            Some(LinuxFamily::Debian) => Self::Apt,
            Some(LinuxFamily::Arch) => Self::Pacman,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Winget => "winget",
            Self::Apt => "apt",
            Self::Pacman => "pacman",
        }
    }

    /// The command that brings system packages up to date, for advice in messages.
    pub fn upgrade_hint(self) -> &'static str {
        match self {
            Self::Winget => "winget upgrade --all",
            Self::Apt => "sudo apt-get update && sudo apt-get upgrade",
            Self::Pacman => "sudo pacman -Syu (or omarchy-update), or re-run with --system-upgrade",
        }
    }
}
