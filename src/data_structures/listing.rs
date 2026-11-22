/// One step as `--list` shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StepInfo {
    pub id: String,
    pub label: String,
    /// Runs with the options the listing was made with.
    pub runs: bool,
    /// Can follow prereleases with `--prerelease`.
    pub offers_prerelease: bool,
}

/// The steps this platform has, in run order.
#[derive(Debug, Clone)]
pub struct Listing {
    pub platform: String,
    pub steps: Vec<StepInfo>,
}

/// How a run ended: its exit code and where its log went.
#[derive(Debug, Clone)]
pub struct Outcome {
    pub code: i32,
    pub log: Option<std::path::PathBuf>,
}
