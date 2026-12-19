use crate::context::Context;
use crate::system::Version;

/// The newest version of a NuGet package (`id` in lower case); prereleases only on request.
pub fn latest_nuget(ctx: &Context, id: &str, prerelease: bool) -> Option<Version> {
    let index = ctx
        .http_json(&format!(
            "https://api.nuget.org/v3-flatcontainer/{id}/index.json"
        ))
        .ok()?;
    index["versions"]
        .as_array()?
        .iter()
        .filter_map(|version| version.as_str())
        .filter_map(|version| version.parse::<Version>().ok())
        .filter(|version| prerelease || !version.is_prerelease())
        .max()
}
