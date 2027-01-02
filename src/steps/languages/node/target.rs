use std::fmt;

use anyhow::{Result, bail};
use serde_json::Value;

use crate::context::Context;
use crate::options::NodeRequest;
use crate::system::Version;

/// The Node release a run should end up with.
#[derive(Debug, Clone)]
pub enum NodeTarget {
    Release(Version),
    /// nodejs.org could not say which release this is.
    /// The version manager resolves it itself.
    Unresolved(NodeRequest),
}

impl NodeTarget {
    /// Asks nodejs.org which release `latest`, `lts` or a line such as `22` is. Fails if a line
    /// has none.
    pub fn resolve(ctx: &Context) -> Result<Self> {
        let request = ctx.args().node();
        if let NodeRequest::Exact(version) = request {
            return Ok(Self::Release(version.clone()));
        }
        let index = ctx.http_json("https://nodejs.org/dist/index.json").ok();
        Self::from_index(request, index.as_ref())
    }

    /// `index` is nodejs.org's list of releases, or `None` when it is unreachable.
    fn from_index(request: &NodeRequest, index: Option<&Value>) -> Result<Self> {
        let releases = index.and_then(Value::as_array);
        let newest = releases.and_then(|releases| newest_release(releases, request));
        match (newest, request) {
            (Some(version), _) => Ok(Self::Release(version)),
            (None, NodeRequest::Line(line)) if releases.is_some() => {
                bail!("there is no Node release {line}; nodejs.org lists none")
            }
            (None, _) => Ok(Self::Unresolved(request.clone())),
        }
    }

    #[must_use]
    pub fn is(&self, version: &Version) -> bool {
        match self {
            Self::Release(target) => target == version,
            Self::Unresolved(_) => false,
        }
    }
}

impl fmt::Display for NodeTarget {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Release(version) => version.fmt(f),
            Self::Unresolved(request) => request.fmt(f),
        }
    }
}

/// The newest Node release that `request` allows.
fn newest_release(releases: &[Value], request: &NodeRequest) -> Option<Version> {
    releases
        .iter()
        // `lts` is false for non-LTS builds and the codename ("Jod") otherwise.
        .filter(|release| *request != NodeRequest::Lts || release["lts"].as_str().is_some())
        .filter_map(|release| release["version"].as_str())
        // The index also lists prereleases (`27.0.0-alpha.0.1.0`) at the top; the managers
        // do not offer those (nvm answers "not found", exit 3).
        .filter_map(|version| Version::full(version.trim_start_matches('v')))
        .filter(|version| request.allows(version))
        // The index is sorted by date, and an older line can get the newest release.
        .max()
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn target(request: &str, index: Option<&Value>) -> Result<String> {
        let request = request.parse().unwrap();
        NodeTarget::from_index(&request, index).map(|target| target.to_string())
    }

    #[test]
    fn the_index_says_which_release_is_meant() {
        let index = json!([
            { "version": "v27.0.0-alpha.0.1.0", "lts": false },
            { "version": "v22.15.1", "lts": "Jod" },
            { "version": "v26.1.0", "lts": false },
            { "version": "v24.3.0", "lts": "Krypton" },
            { "version": "v22.14.2", "lts": "Jod" },
            { "version": "v22.14.0", "lts": "Jod" },
        ]);
        for (request, release) in [
            ("latest", "26.1.0"),
            ("lts", "24.3.0"),
            ("22", "22.15.1"),
            ("22.14", "22.14.2"),
        ] {
            assert_eq!(target(request, Some(&index)).unwrap(), release);
        }
        for line in ["99", "22.99"] {
            let error = target(line, Some(&index)).unwrap_err().to_string();
            assert!(
                error.contains(&format!("no Node release {line};")),
                "{error}"
            );
        }
    }

    #[test]
    fn without_the_index_the_version_manager_decides() {
        for request in ["latest", "lts", "22", "22.14"] {
            assert_eq!(target(request, None).unwrap(), request);
        }
    }

    #[test]
    fn a_target_that_nobody_resolved_is_no_version() {
        let version: Version = "22.14.0".parse().unwrap();
        assert!(NodeTarget::Release(version.clone()).is(&version));
        assert!(!NodeTarget::Unresolved(NodeRequest::Latest).is(&version));
    }
}
