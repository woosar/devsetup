use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context as _, Result, bail};

use crate::system::platform::cpu_arch::CpuArch;
use crate::system::platform::os::{LinuxHost, Os};
use crate::system::platform::os_release::OsRelease;

/// What this run is executing on. Decides which steps exist and how each one installs.
#[derive(Debug, Clone)]
pub struct Platform {
    os: Os,
    arch: CpuArch,
    /// Human-readable, e.g. `Windows`, `Ubuntu 24.04.3 LTS`, `Arch Linux`.
    name: String,
    home: PathBuf,
}

impl Platform {
    pub fn detect() -> Result<Self> {
        let arch = CpuArch::detect()?;
        let home = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" })
            .map(PathBuf::from)
            .context("cannot determine the home directory")?;
        let (os, name) = match std::env::consts::OS {
            "windows" => (Os::Windows, "Windows".to_string()),
            "linux" => {
                let release =
                    OsRelease::new(&fs::read_to_string("/etc/os-release").unwrap_or_default());
                let kernel = fs::read_to_string("/proc/version").unwrap_or_default();
                let os = Os::Linux {
                    family: release.family()?,
                    host: LinuxHost::from_kernel(&kernel),
                };
                (os, release.name().to_string())
            }
            other => bail!("unsupported operating system: {other}"),
        };
        Ok(Self {
            os,
            arch,
            name,
            home,
        })
    }

    #[must_use]
    pub fn os(&self) -> Os {
        self.os
    }

    #[must_use]
    pub fn arch(&self) -> CpuArch {
        self.arch
    }

    /// The user's home directory.
    #[must_use]
    pub fn home(&self) -> &Path {
        &self.home
    }

    #[must_use]
    pub fn is_windows(&self) -> bool {
        match self.os {
            Os::Windows => true,
            Os::Linux { .. } => false,
        }
    }

    #[must_use]
    pub fn is_linux(&self) -> bool {
        !self.is_windows()
    }

    #[must_use]
    pub fn is_wsl(&self) -> bool {
        match self.os {
            Os::Linux { host, .. } => host == LinuxHost::Wsl,
            Os::Windows => false,
        }
    }

    #[must_use]
    pub fn describe(&self) -> String {
        let wsl = if self.is_wsl() { " (WSL)" } else { "" };
        format!("{}{wsl}, {}", self.name, self.arch.kubectx_name())
    }
}
