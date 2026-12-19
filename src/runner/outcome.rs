use std::path::{Path, PathBuf};

/// How a run ended: its exit code and where its log went.
#[derive(Debug, Clone)]
pub struct Outcome {
    code: i32,
    log: Option<PathBuf>,
}

impl Outcome {
    pub fn new(code: i32, log: Option<PathBuf>) -> Self {
        Self { code, log }
    }

    pub fn code(&self) -> i32 {
        self.code
    }

    /// `None` when the run wrote no log.
    pub fn log(&self) -> Option<&Path> {
        self.log.as_deref()
    }
}
