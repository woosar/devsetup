use anyhow::{Result, bail};

use crate::system::platform::linux_family::LinuxFamily;

/// What `/etc/os-release` says about a Linux distro.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OsRelease {
    /// The distro's own id, then the ones it is like.
    ids: Vec<String>,
    name: String,
}

impl OsRelease {
    #[must_use]
    pub fn new(text: &str) -> Self {
        let field = |key: &str| {
            text.lines()
                .find_map(|line| line.strip_prefix(key)?.strip_prefix('='))
                .map(|value| value.trim_matches('"'))
                .unwrap_or_default()
        };
        let ids = [field("ID"), field("ID_LIKE")];
        Self {
            ids: ids
                .iter()
                .flat_map(|ids| ids.split_whitespace())
                .map(str::to_string)
                .collect(),
            name: Some(field("PRETTY_NAME"))
                .filter(|name| !name.is_empty())
                .unwrap_or("Linux")
                .to_string(),
        }
    }

    /// Human-readable, e.g. `Ubuntu 24.04.3 LTS`.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn family(&self) -> Result<LinuxFamily> {
        let is = |wanted: &str| self.ids.iter().any(|id| id == wanted);
        if is("arch") {
            Ok(LinuxFamily::Arch)
        } else if is("debian") || is("ubuntu") {
            Ok(LinuxFamily::Debian)
        } else {
            bail!(
                "unsupported Linux distribution '{}': only apt- and pacman-based distros are supported",
                self.ids.join(" ")
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn derivatives_belong_to_the_family_they_are_like() {
        let ubuntu = OsRelease::new(
            "PRETTY_NAME=\"Ubuntu 24.04.3 LTS\"\nVERSION_ID=\"24.04\"\nID=ubuntu\nID_LIKE=debian\n",
        );
        assert_eq!(ubuntu.family().unwrap(), LinuxFamily::Debian);
        assert_eq!(ubuntu.name(), "Ubuntu 24.04.3 LTS");
        let mint = OsRelease::new("ID=linuxmint\nID_LIKE=\"ubuntu debian\"\n");
        assert_eq!(mint.family().unwrap(), LinuxFamily::Debian);
        let endeavour = OsRelease::new("ID=endeavouros\nID_LIKE=arch\n");
        assert_eq!(endeavour.family().unwrap(), LinuxFamily::Arch);
    }

    #[test]
    fn other_distros_are_refused_by_name() {
        let error = OsRelease::new("ID=fedora\n").family().unwrap_err();
        assert!(error.to_string().contains("'fedora'"));
        assert_eq!(OsRelease::new("").name(), "Linux");
    }
}
