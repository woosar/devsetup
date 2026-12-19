use std::fmt;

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
    /// Asks nodejs.org which release `latest` or `lts` is.
    pub fn resolve(ctx: &Context) -> Self {
        let request = ctx.args().node();
        let release = match request {
            NodeRequest::Exact(version) => Some(version.clone()),
            NodeRequest::Latest | NodeRequest::Lts => newest_release(ctx, request),
        };
        release.map_or_else(|| Self::Unresolved(request.clone()), Self::Release)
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

/// The newest Node release in nodejs.org's index; `None` when it is unreachable.
fn newest_release(ctx: &Context, request: &NodeRequest) -> Option<Version> {
    let index = ctx.http_json("https://nodejs.org/dist/index.json").ok()?;
    index
        .as_array()?
        .iter()
        // `lts` is false for non-LTS builds and the codename ("Jod") otherwise.
        .filter(|release| *request != NodeRequest::Lts || release["lts"].as_str().is_some())
        .filter_map(|release| release["version"].as_str())
        // The index also lists prereleases (`27.0.0-alpha.0.1.0`) at the top; the managers
        // do not offer those (nvm answers "not found", exit 3).
        .find_map(|version| Version::full(version.trim_start_matches('v')))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_target_that_nobody_resolved_is_no_version() {
        let version: Version = "22.14.0".parse().unwrap();
        assert!(NodeTarget::Release(version.clone()).is(&version));
        assert!(!NodeTarget::Unresolved(NodeRequest::Latest).is(&version));
    }
}
