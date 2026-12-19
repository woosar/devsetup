use std::fs;
use std::path::PathBuf;

use anyhow::{Context as _, Result, bail};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Os {
    Windows,
    Linux,
}

/// The package-manager family of a Linux distro, read from `/etc/os-release`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinuxFamily {
    /// Ubuntu, Debian and derivatives: `apt`.
    Debian,
    /// Arch, Omarchy, EndeavourOS, Manjaro: `pacman`.
    Arch,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CpuArch {
    X64,
    Arm64,
}

impl CpuArch {
    /// `amd64` / `arm64`, as used by Kubernetes, helm and fzf release assets.
    pub fn go_name(self) -> &'static str {
        match self {
            CpuArch::X64 => "amd64",
            CpuArch::Arm64 => "arm64",
        }
    }

    /// `x86_64` / `arm64`, as used by kubectx release assets.
    pub fn kubectx_name(self) -> &'static str {
        match self {
            CpuArch::X64 => "x86_64",
            CpuArch::Arm64 => "arm64",
        }
    }

    /// `x86_64` / `aarch_64`, as used by protoc release assets.
    pub fn protoc_name(self) -> &'static str {
        match self {
            CpuArch::X64 => "x86_64",
            CpuArch::Arm64 => "aarch_64",
        }
    }
}

/// What this run is executing on. Decides which steps exist and how each one installs.
#[derive(Debug)]
pub struct Platform {
    pub os: Os,
    pub arch: CpuArch,
    /// `None` on Windows.
    pub linux_family: Option<LinuxFamily>,
    /// Human-readable, e.g. `Windows`, `Ubuntu 24.04.3 LTS`, `Arch Linux`.
    pub name: String,
    pub is_wsl: bool,
    pub home: PathBuf,
}

impl Platform {
    pub fn detect() -> Result<Self> {
        let arch = match std::env::consts::ARCH {
            "x86_64" => CpuArch::X64,
            "aarch64" => CpuArch::Arm64,
            other => bail!("unsupported CPU architecture: {other}"),
        };
        let home = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" })
            .map(PathBuf::from)
            .context("cannot determine the home directory")?;

        match std::env::consts::OS {
            "windows" => Ok(Self {
                os: Os::Windows,
                arch,
                linux_family: None,
                name: "Windows".into(),
                is_wsl: false,
                home,
            }),
            "linux" => {
                let os_release = fs::read_to_string("/etc/os-release").unwrap_or_default();
                let field = |key: &str| {
                    os_release
                        .lines()
                        .find_map(|line| line.strip_prefix(&format!("{key}=")))
                        .map(|value| value.trim_matches('"').to_string())
                        .unwrap_or_default()
                };
                let ids = format!("{} {}", field("ID"), field("ID_LIKE"));
                let family = if ids.split_whitespace().any(|id| id == "arch") {
                    LinuxFamily::Arch
                } else if ids
                    .split_whitespace()
                    .any(|id| id == "debian" || id == "ubuntu")
                {
                    LinuxFamily::Debian
                } else {
                    bail!(
                        "unsupported Linux distribution '{}': only apt- and pacman-based distros are supported",
                        ids.trim()
                    );
                };
                let name = Some(field("PRETTY_NAME"))
                    .filter(|name| !name.is_empty())
                    .unwrap_or_else(|| "Linux".into());
                let is_wsl = fs::read_to_string("/proc/version")
                    .is_ok_and(|version| version.to_lowercase().contains("microsoft"));
                Ok(Self {
                    os: Os::Linux,
                    arch,
                    linux_family: Some(family),
                    name,
                    is_wsl,
                    home,
                })
            }
            other => bail!("unsupported operating system: {other}"),
        }
    }

    pub fn is_windows(&self) -> bool {
        self.os == Os::Windows
    }

    pub fn is_linux(&self) -> bool {
        self.os == Os::Linux
    }

    pub fn describe(&self) -> String {
        let arch = match self.arch {
            CpuArch::X64 => "x86_64",
            CpuArch::Arm64 => "arm64",
        };
        let wsl = if self.is_wsl { " (WSL)" } else { "" };
        format!("{}{wsl}, {arch}", self.name)
    }
}
