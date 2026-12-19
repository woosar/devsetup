use crate::system::platform::linux_family::LinuxFamily;

/// The operating system, with what only exists on Linux in its Linux variant.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Os {
    Windows,
    Linux {
        family: LinuxFamily,
        host: LinuxHost,
    },
}

/// What Linux runs on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinuxHost {
    Native,
    Wsl,
}

impl LinuxHost {
    /// `kernel` is the content of `/proc/version`, where WSL's kernel names Microsoft.
    #[must_use]
    pub fn from_kernel(kernel: &str) -> Self {
        if kernel.to_lowercase().contains("microsoft") {
            Self::Wsl
        } else {
            Self::Native
        }
    }
}
