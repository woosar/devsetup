use std::fmt;

use crate::context::Context;
use crate::system::Version;

/// The Node release a run should end up with.
#[derive(Debug, Clone)]
pub enum NodeTarget {
    Release(Version),
    /// What `--node-version` asked for, when nodejs.org could not say which release that is.
    /// The version manager resolves it itself.
    Requested(String),
}

impl NodeTarget {
    /// Resolves `latest` / `lts` / an explicit version into `x.y.z`.
    pub fn resolve(ctx: &Context) -> Self {
        let requested = ctx.args.node_version.trim().trim_start_matches('v');
        full_version(requested)
            .or_else(|| newest_release(ctx, requested == "lts"))
            .map_or_else(
                || Self::Requested(ctx.args.node_version.clone()),
                Self::Release,
            )
    }

    #[must_use]
    pub fn is(&self, version: &Version) -> bool {
        match self {
            Self::Release(target) => target == version,
            Self::Requested(_) => false,
        }
    }
}

impl fmt::Display for NodeTarget {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Release(version) => version.fmt(f),
            Self::Requested(requested) => f.pad(requested),
        }
    }
}

/// The newest Node release in nodejs.org's index; `None` when it is unreachable.
fn newest_release(ctx: &Context, lts_only: bool) -> Option<Version> {
    let index = ctx.http_json("https://nodejs.org/dist/index.json").ok()?;
    index
        .as_array()?
        .iter()
        // `lts` is false for non-LTS builds and the codename ("Jod") otherwise.
        .filter(|release| !lts_only || release["lts"].as_str().is_some())
        .filter_map(|release| release["version"].as_str())
        // The index also lists prereleases (`27.0.0-alpha.0.1.0`) at the top; the managers
        // do not offer those (nvm answers "not found", exit 3).
        .find_map(|version| full_version(version.trim_start_matches('v')))
}

/// `text` as a version if it is `x.y.z` with numeric parts only, no prerelease suffix.
#[must_use]
pub fn full_version(text: &str) -> Option<Version> {
    let version: Version = text.parse().ok()?;
    let is_full = text.split('.').count() == 3 && !version.is_prerelease();
    is_full.then_some(version)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_complete_releases_are_full_versions() {
        assert!(full_version("22.14.0").is_some());
        for text in [
            "22",
            "22.14",
            "27.0.0-alpha",
            "27.0.0-alpha.0.1.0",
            "latest",
        ] {
            assert!(full_version(text).is_none(), "{text}");
        }
    }

    #[test]
    fn a_target_that_nobody_resolved_is_no_version() {
        let version: Version = "22.14.0".parse().unwrap();
        assert!(NodeTarget::Release(version.clone()).is(&version));
        assert!(!NodeTarget::Requested("latest".into()).is(&version));
    }
}
