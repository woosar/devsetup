use std::path::PathBuf;

/// How a run ended: its exit code and where its log went.
#[derive(Debug, Clone)]
pub struct Outcome {
    pub code: i32,
    pub log: Option<PathBuf>,
}
