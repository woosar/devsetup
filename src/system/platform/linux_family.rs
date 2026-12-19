/// The package-manager family of a Linux distro, read from `/etc/os-release`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinuxFamily {
    /// Ubuntu, Debian and derivatives: `apt`.
    Debian,
    /// Arch, Omarchy, EndeavourOS, Manjaro: `pacman`.
    Arch,
}
