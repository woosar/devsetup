use crate::system::Version;

/// Which releases a step follows.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Track {
    #[default]
    Stable,
    /// Release candidates and previews too.
    Prerelease,
}

impl Track {
    #[must_use]
    pub fn accepts(self, version: &Version) -> bool {
        match self {
            Self::Stable => !version.is_prerelease(),
            Self::Prerelease => true,
        }
    }
}
