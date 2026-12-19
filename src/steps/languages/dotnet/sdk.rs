use std::path::PathBuf;

use crate::programs::Programs;
use crate::steps::languages::dotnet::channel::Channel;
use crate::system::Version;

/// Installed SDK versions from `dotnet --list-sdks` (`10.0.100 [C:\Program Files\dotnet\sdk]`).
pub fn installed_sdks(programs: &Programs) -> Vec<(Version, PathBuf)> {
    let Some(run) = programs.capture("dotnet", &["--list-sdks"]) else {
        return Vec::new();
    };
    run.stdout()
        .lines()
        .filter_map(|line| {
            let (version, path) = line.trim().split_once(' ')?;
            Some((
                version.parse().ok()?,
                PathBuf::from(path.trim().trim_start_matches('[').trim_end_matches(']')),
            ))
        })
        .collect()
}

pub fn channel_sdks(programs: &Programs, channel: &Channel) -> Vec<(Version, PathBuf)> {
    let prefix = format!("{}.", channel.major());
    installed_sdks(programs)
        .into_iter()
        .filter(|(version, _)| version.as_str().starts_with(&prefix))
        .collect()
}

#[must_use]
pub fn newest(sdks: &[(Version, PathBuf)]) -> Option<(Version, PathBuf)> {
    sdks.iter()
        .max_by(|(left, _), (right, _)| left.cmp(right))
        .cloned()
}
