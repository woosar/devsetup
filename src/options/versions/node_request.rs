use std::fmt;
use std::str::FromStr;

use crate::options::versions::node_line::NodeLine;
use crate::system::Version;

/// The Node version that `--node-version` asks for.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum NodeRequest {
    #[default]
    Latest,
    Lts,
    /// The newest release of a major or minor version.
    Line(NodeLine),
    Exact(Version),
}

impl NodeRequest {
    /// Whether `version` can be what was asked for. Any release can be the latest one, and a
    /// version doesn't tell whether it has long-term support.
    #[must_use]
    pub fn allows(&self, version: &Version) -> bool {
        match self {
            Self::Latest | Self::Lts => true,
            Self::Line(line) => line.contains(version),
            Self::Exact(exact) => exact == version,
        }
    }
}

impl FromStr for NodeRequest {
    type Err = InvalidNodeRequest;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        match text.trim().to_lowercase().as_str() {
            "latest" => Ok(Self::Latest),
            "lts" => Ok(Self::Lts),
            other => {
                let number = other.trim_start_matches('v');
                Version::full(number)
                    .map(Self::Exact)
                    .or_else(|| number.parse().ok().map(Self::Line))
                    .ok_or(InvalidNodeRequest)
            }
        }
    }
}

impl fmt::Display for NodeRequest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Latest => f.pad("latest"),
            Self::Lts => f.pad("lts"),
            Self::Line(line) => line.fmt(f),
            Self::Exact(version) => version.fmt(f),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InvalidNodeRequest;

impl fmt::Display for InvalidNodeRequest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("use 'latest', 'lts', a line like 22 or 22.14, or a version like 22.14.0")
    }
}

impl std::error::Error for InvalidNodeRequest {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn takes_keywords_lines_and_exact_versions() {
        assert_eq!("latest".parse(), Ok(NodeRequest::Latest));
        assert_eq!("LTS".parse(), Ok(NodeRequest::Lts));
        let exact: NodeRequest = "v22.14.0".parse().unwrap();
        assert_eq!(exact.to_string(), "22.14.0");
        for (text, line) in [("22", "22"), ("v22.14", "22.14")] {
            assert_eq!(text.parse(), Ok(NodeRequest::Line(line.parse().unwrap())));
        }
    }

    #[test]
    fn a_line_allows_only_its_releases() {
        let version: Version = "22.14.0".parse().unwrap();
        for (request, allows) in [
            ("latest", true),
            ("22", true),
            ("22.14.0", true),
            ("24", false),
        ] {
            let request: NodeRequest = request.parse().unwrap();
            assert_eq!(request.allows(&version), allows, "{request}");
        }
    }

    #[test]
    fn rejects_what_would_silently_mean_something_else() {
        for text in ["", "22.x", "22.", "ltss", "22.14.0-rc.1"] {
            assert!(text.parse::<NodeRequest>().is_err(), "{text}");
        }
    }
}
