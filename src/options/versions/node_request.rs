use std::fmt;
use std::str::FromStr;

use crate::system::Version;

/// The Node version that `--node-version` asks for.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum NodeRequest {
    #[default]
    Latest,
    Lts,
    Exact(Version),
}

impl FromStr for NodeRequest {
    type Err = InvalidNodeRequest;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        match text.trim().to_lowercase().as_str() {
            "latest" => Ok(Self::Latest),
            "lts" => Ok(Self::Lts),
            other => Version::full(other.trim_start_matches('v'))
                .map(Self::Exact)
                .ok_or(InvalidNodeRequest),
        }
    }
}

impl fmt::Display for NodeRequest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Latest => f.pad("latest"),
            Self::Lts => f.pad("lts"),
            Self::Exact(version) => version.fmt(f),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InvalidNodeRequest;

impl fmt::Display for InvalidNodeRequest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("use 'latest', 'lts' or an exact version like 22.14.0")
    }
}

impl std::error::Error for InvalidNodeRequest {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn takes_keywords_and_exact_versions() {
        assert_eq!("latest".parse(), Ok(NodeRequest::Latest));
        assert_eq!("LTS".parse(), Ok(NodeRequest::Lts));
        let exact: NodeRequest = "v22.14.0".parse().unwrap();
        assert_eq!(exact.to_string(), "22.14.0");
    }

    #[test]
    fn rejects_what_would_silently_mean_something_else() {
        for text in ["", "22", "22.14", "ltss", "22.14.0-rc.1"] {
            assert!(text.parse::<NodeRequest>().is_err(), "{text}");
        }
    }
}
