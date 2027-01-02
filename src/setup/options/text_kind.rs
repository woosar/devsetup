use crate::options::{DotNetChannel, NodeRequest};
use crate::system::Version;

/// What the text of an option has to be.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextKind {
    NodeVersion,
    DotNetChannel,
    Version,
    Directory,
}

impl TextKind {
    /// Reads `text` like the command line does, and says what is wrong with it. An empty text
    /// is fine, because it stands for the default.
    pub fn check(self, text: &str) -> Result<(), String> {
        if text.is_empty() {
            return Ok(());
        }
        match self {
            Self::NodeVersion => text
                .parse::<NodeRequest>()
                .map(drop)
                .map_err(|err| err.to_string()),
            Self::DotNetChannel => text
                .parse::<DotNetChannel>()
                .map(drop)
                .map_err(|err| err.to_string()),
            Self::Version => text
                .parse::<Version>()
                .map(drop)
                .map_err(|err| err.to_string()),
            Self::Directory => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_what_the_command_line_accepts() {
        for (kind, text) in [
            (TextKind::NodeVersion, "lts"),
            (TextKind::NodeVersion, "22"),
            (TextKind::NodeVersion, "22.14.0"),
            (TextKind::DotNetChannel, "10"),
            (TextKind::Version, "34.0"),
            (TextKind::Directory, "C:/some logs"),
            (TextKind::NodeVersion, ""),
            (TextKind::Version, ""),
        ] {
            assert_eq!(kind.check(text), Ok(()), "{kind:?} {text}");
        }
    }

    #[test]
    fn says_what_is_wrong() {
        for (kind, text, hint) in [
            (TextKind::NodeVersion, "22.x", "'latest', 'lts'"),
            (TextKind::DotNetChannel, "10.0.1xx", "a major version"),
            (TextKind::Version, "new", "not a version"),
        ] {
            assert!(kind.check(text).unwrap_err().contains(hint), "{text}");
        }
    }
}
