use anyhow::{Result, bail};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CpuArch {
    X64,
    Arm64,
}

impl CpuArch {
    pub fn detect() -> Result<Self> {
        match std::env::consts::ARCH {
            "x86_64" => Ok(Self::X64),
            "aarch64" => Ok(Self::Arm64),
            other => bail!("unsupported CPU architecture: {other}"),
        }
    }

    /// `amd64` / `arm64`, as used by Kubernetes, helm and fzf release assets.
    #[must_use]
    pub fn go_name(self) -> &'static str {
        match self {
            Self::X64 => "amd64",
            Self::Arm64 => "arm64",
        }
    }

    /// `x86_64` / `arm64`, as used by kubectx release assets and devsetup's own output.
    #[must_use]
    pub fn kubectx_name(self) -> &'static str {
        match self {
            Self::X64 => "x86_64",
            Self::Arm64 => "arm64",
        }
    }

    /// `x86_64` / `aarch64`, as in Rust's target names.
    #[must_use]
    pub fn rust_name(self) -> &'static str {
        match self {
            Self::X64 => "x86_64",
            Self::Arm64 => "aarch64",
        }
    }

    /// `x86_64` / `aarch_64`, as used by protoc release assets.
    #[must_use]
    pub fn protoc_name(self) -> &'static str {
        match self {
            Self::X64 => "x86_64",
            Self::Arm64 => "aarch_64",
        }
    }
}
