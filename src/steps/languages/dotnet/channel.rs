use std::fmt;

use anyhow::{Context as _, Result, bail};
use serde_json::Value;

use crate::context::Context;
use crate::options::{DotNetChannel, Track};

const RELEASES_INDEX: &str =
    "https://builds.dotnet.microsoft.com/dotnet/release-metadata/releases-index.json";

/// One major .NET channel from the release index.
#[derive(Debug, Clone)]
pub struct Channel {
    major: u32,
    phase: ChannelPhase,
}

/// Where the channel itself is in its life, whatever releases the user follows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ChannelPhase {
    /// Preview or release candidate, not GA yet.
    Preview,
    Released,
}

impl Channel {
    #[must_use]
    pub fn major(&self) -> u32 {
        self.major
    }

    #[must_use]
    pub fn is_preview(&self) -> bool {
        self.phase == ChannelPhase::Preview
    }
}

impl fmt::Display for Channel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.is_preview() {
            write!(f, "{} (preview)", self.major)
        } else {
            write!(f, "{}", self.major)
        }
    }
}

/// Turns `--dotnet-channel` into a concrete major. An explicit major only consults the
/// index to learn whether it is still in preview, so it also works offline.
pub fn resolve_channel(ctx: &Context, track: Track) -> Result<Channel> {
    let index = ctx.http_json(RELEASES_INDEX);
    match ctx.args().dotnet() {
        DotNetChannel::Major(major) => {
            let known = index.map(|index| channels(&index)).unwrap_or_default();
            explicit_channel(major, &known, track)
        }
        DotNetChannel::Latest => {
            let index = index
                .context("cannot read the .NET release index to resolve the 'latest' channel")?;
            newest_channel(channels(&index), track)
                .context("the .NET release index lists no supported channel")
        }
    }
}

fn explicit_channel(major: u32, known: &[Channel], track: Track) -> Result<Channel> {
    let is_preview = known
        .iter()
        .any(|channel| channel.major == major && channel.is_preview());
    if is_preview && track == Track::Stable {
        bail!(
            ".NET {major} has no stable release yet; add --prerelease dotnet to follow its previews"
        );
    }
    let phase = if is_preview {
        ChannelPhase::Preview
    } else {
        ChannelPhase::Released
    };
    Ok(Channel { major, phase })
}

#[must_use]
fn newest_channel(channels: Vec<Channel>, track: Track) -> Option<Channel> {
    channels
        .into_iter()
        .filter(|channel| track == Track::Prerelease || !channel.is_preview())
        .max_by_key(Channel::major)
}

/// Every channel in the release index that is not end-of-life.
#[must_use]
fn channels(index: &Value) -> Vec<Channel> {
    index["releases-index"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|entry| {
            let major = entry["channel-version"].as_str()?.split('.').next()?;
            let phase = match entry["support-phase"].as_str()? {
                "eol" => return None,
                "preview" | "go-live" => ChannelPhase::Preview,
                _ => ChannelPhase::Released,
            };
            Some(Channel {
                major: major.parse().ok()?,
                phase,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn index() -> Vec<Channel> {
        channels(&serde_json::json!({ "releases-index": [
            { "channel-version": "11.0", "support-phase": "go-live" },
            { "channel-version": "10.0", "support-phase": "active" },
            { "channel-version": "7.0", "support-phase": "eol" },
        ]}))
    }

    #[test]
    fn eol_channels_are_dropped_and_go_live_counts_as_preview() {
        let found: Vec<_> = index()
            .iter()
            .map(|channel| (channel.major(), channel.is_preview()))
            .collect();
        assert_eq!(found, [(11, true), (10, false)]);
    }

    #[test]
    fn the_track_decides_about_previews() {
        let newest = |track| newest_channel(index(), track).map(|channel| channel.major());
        assert_eq!(newest(Track::Stable), Some(10));
        assert_eq!(newest(Track::Prerelease), Some(11));
        assert!(explicit_channel(11, &index(), Track::Stable).is_err());
        assert!(explicit_channel(11, &index(), Track::Prerelease).is_ok());
        assert!(explicit_channel(9, &[], Track::Stable).is_ok());
    }
}
