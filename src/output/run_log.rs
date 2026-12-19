use std::fs::File;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use anyhow::{Context as _, Result};

use crate::system::utc_timestamp;

/// The run log: a full transcript of the screen plus every command the run executed.
#[derive(Debug)]
pub struct RunLog {
    path: PathBuf,
    file: File,
}

impl RunLog {
    /// Opens `path` as the run log and writes `header` to it.
    pub fn create(path: &Path, header: &str) -> Result<Self> {
        let mut file =
            File::create(path).with_context(|| format!("cannot create {}", path.display()))?;
        file.write_all(header.as_bytes())?;
        Ok(Self {
            path: path.to_path_buf(),
            file,
        })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Appends one timestamped line.
    pub fn write_line(&mut self, text: &str) -> io::Result<()> {
        writeln!(self.file, "{} {text}", utc_timestamp("%H:%M:%S"))
    }
}
