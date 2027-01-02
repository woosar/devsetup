use std::fmt;
use std::str::FromStr;

use crate::system::Version;

/// A Node major version such as `22`, or one of its minor versions such as `22.14`. It stands
/// for its newest release.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NodeLine {
    major: u64,
    minor: Option<u64>,
}

impl NodeLine {
    /// Whether `version`, which has all three parts, is a release of this line.
    #[must_use]
    pub fn contains(self, version: &Version) -> bool {
        version
            .as_str()
            .trim_start_matches('v')
            .starts_with(&format!("{self}."))
    }
}

impl FromStr for NodeLine {
    type Err = InvalidNodeLine;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let number = |part: &str| {
            part.chars()
                .all(|character| character.is_ascii_digit())
                .then(|| part.parse().ok())
                .flatten()
                .ok_or(InvalidNodeLine)
        };
        Ok(match text.split_once('.') {
            Some((major, minor)) => Self {
                major: number(major)?,
                minor: Some(number(minor)?),
            },
            None => Self {
                major: number(text)?,
                minor: None,
            },
        })
    }
}

impl fmt::Display for NodeLine {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.minor {
            Some(minor) => write!(f, "{}.{minor}", self.major),
            None => write!(f, "{}", self.major),
        }
    }
}

/// The text is neither a major version nor one with a minor version.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InvalidNodeLine;

impl fmt::Display for InvalidNodeLine {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("use a major version like 22, or a minor one like 22.14")
    }
}

impl std::error::Error for InvalidNodeLine {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_has_one_or_two_numbers() {
        for text in ["22", "22.14", "22.0"] {
            assert_eq!(text.parse::<NodeLine>().unwrap().to_string(), text);
        }
        for text in ["", "22.", ".14", "+22", "22.x", "22.14.0", "new"] {
            assert!(text.parse::<NodeLine>().is_err(), "{text}");
        }
    }

    #[test]
    fn contains_only_its_own_releases() {
        let contains = |line: &str, version: &str| {
            let line: NodeLine = line.parse().unwrap();
            line.contains(&version.parse().unwrap())
        };
        assert!(contains("22", "22.14.0") && contains("22", "v22.0.0"));
        assert!(contains("22.14", "22.14.3"));
        assert!(!contains("22", "2.2.0") && !contains("2", "22.14.0"));
        assert!(!contains("22.1", "22.14.0"));
    }
}
