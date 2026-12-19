use crate::context::Context;

/// Resolves `latest` / `lts` / an explicit version into `x.y.z`; `None` when nodejs.org is
/// unreachable (the manager then resolves the keyword itself).
pub fn resolve_target(ctx: &Context) -> Option<String> {
    let requested = ctx
        .args
        .node_version
        .trim()
        .trim_start_matches('v')
        .to_string();
    if is_plain_version(&requested) {
        return Some(requested);
    }
    let index = ctx.http_json("https://nodejs.org/dist/index.json").ok()?;
    let releases = index.as_array()?;
    let lts_only = requested == "lts";
    releases
        .iter()
        // `lts` is false for non-LTS builds and the codename ("Jod") otherwise.
        .filter(|release| !lts_only || release["lts"].as_str().is_some())
        .filter_map(|release| release["version"].as_str())
        .map(|version| version.trim_start_matches('v'))
        // The index also lists prereleases (`27.0.0-alpha.0.1.0`) at the top; the managers
        // do not offer those (nvm answers "not found", exit 3).
        .find(|version| is_plain_version(version))
        .map(str::to_string)
}

/// `x.y.z` with numeric parts only, no prerelease suffix.
fn is_plain_version(version: &str) -> bool {
    version.split('.').count() == 3 && version.split('.').all(|part| part.parse::<u64>().is_ok())
}
