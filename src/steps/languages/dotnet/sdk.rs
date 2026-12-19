use std::path::PathBuf;

use crate::programs::Programs;
use crate::steps::languages::dotnet::channel::Channel;
use crate::system;

/// Installed SDK versions from `dotnet --list-sdks` (`10.0.100 [C:\Program Files\dotnet\sdk]`).
pub fn installed_sdks(programs: &Programs) -> Vec<(String, PathBuf)> {
    let Some(run) = programs.capture("dotnet", &["--list-sdks"]) else {
        return Vec::new();
    };
    run.stdout
        .lines()
        .filter_map(|line| {
            let (version, path) = line.trim().split_once(' ')?;
            Some((
                version.to_string(),
                PathBuf::from(path.trim().trim_start_matches('[').trim_end_matches(']')),
            ))
        })
        .collect()
}

pub fn channel_sdks(programs: &Programs, channel: &Channel) -> Vec<(String, PathBuf)> {
    let prefix = format!("{}.", channel.major());
    installed_sdks(programs)
        .into_iter()
        .filter(|(version, _)| version.starts_with(&prefix))
        .collect()
}

pub fn newest(sdks: &[(String, PathBuf)]) -> Option<(String, PathBuf)> {
    sdks.iter()
        .max_by_key(|(version, _)| system::release_order(version))
        .cloned()
}
