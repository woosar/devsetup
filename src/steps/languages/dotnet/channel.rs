use std::fmt;

use anyhow::{Context as _, Result, bail};
use serde_json::Value;

use crate::context::Context;

const RELEASES_INDEX: &str =
    "https://builds.dotnet.microsoft.com/dotnet/release-metadata/releases-index.json";

/// One major .NET channel from the release index.
#[derive(Debug, Clone)]
pub struct Channel {
    major: String,
    /// Still in preview or release-candidate phase, not GA yet.
    preview: bool,
}

impl Channel {
    #[must_use]
    pub fn major(&self) -> &str {
        &self.major
    }

    #[must_use]
    pub fn is_preview(&self) -> bool {
        self.preview
    }
}

impl fmt::Display for Channel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.preview {
            write!(f, "{} (preview)", self.major)
        } else {
            write!(f, "{}", self.major)
        }
    }
}

/// Turns `--dotnet-channel` into a concrete major. An explicit major only consults the
/// index to learn whether it is still in preview, so it also works offline.
pub fn resolve_channel(ctx: &Context, prerelease: bool) -> Result<Channel> {
    let wanted = ctx.args.dotnet_channel.trim().to_lowercase();
    let index = ctx.http_json(RELEASES_INDEX);
    if wanted != "latest" {
        let major = wanted.trim_end_matches(".0").to_string();
        let preview = index.ok().is_some_and(|index| {
            channels(&index)
                .iter()
                .any(|channel| channel.major == major && channel.preview)
        });
        if preview && !prerelease {
            bail!(
                ".NET {major} has no stable release yet; add --prerelease dotnet to follow its previews"
            );
        }
        return Ok(Channel { major, preview });
    }
    let index =
        index.context("cannot read the .NET release index to resolve the 'latest' channel")?;
    channels(&index)
        .into_iter()
        .filter(|channel| prerelease || !channel.preview)
        .max_by_key(|channel| channel.major.parse::<u64>().unwrap_or_default())
        .context("the .NET release index lists no supported channel")
}

/// Every channel in the release index that is not end-of-life.
#[must_use]
fn channels(index: &Value) -> Vec<Channel> {
    index["releases-index"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|entry| {
            let major = entry["channel-version"]
                .as_str()?
                .split('.')
                .next()?
                .to_string();
            match entry["support-phase"].as_str()? {
                "eol" => None,
                phase => Some(Channel {
                    major,
                    preview: matches!(phase, "preview" | "go-live"),
                }),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn eol_channels_are_dropped_and_go_live_counts_as_preview() {
        let index = serde_json::json!({ "releases-index": [
            { "channel-version": "11.0", "support-phase": "go-live" },
            { "channel-version": "10.0", "support-phase": "active" },
            { "channel-version": "7.0", "support-phase": "eol" },
        ]});
        let found: Vec<_> = channels(&index)
            .into_iter()
            .map(|channel| (channel.major, channel.preview))
            .collect();
        assert_eq!(found, [("11".to_string(), true), ("10".to_string(), false)]);
    }
}
