use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use anyhow::{Context as _, Result};

use crate::system::utc_timestamp;

/// The run log: a full transcript of the screen plus every command the run executed.
static LOG: Mutex<Option<(PathBuf, File)>> = Mutex::new(None);

/// Opens `path` as the run log and writes `header` to it.
pub fn start_log(path: &Path, header: &str) -> Result<()> {
    let mut file =
        File::create(path).with_context(|| format!("cannot create {}", path.display()))?;
    file.write_all(header.as_bytes())?;
    *LOG.lock().unwrap_or_else(|poison| poison.into_inner()) = Some((path.to_path_buf(), file));
    Ok(())
}

/// Closes the run log, so a later run in the same process starts its own.
pub fn end_log() {
    *LOG.lock().unwrap_or_else(|poison| poison.into_inner()) = None;
}

pub fn log_path() -> Option<PathBuf> {
    LOG.lock()
        .unwrap_or_else(|poison| poison.into_inner())
        .as_ref()
        .map(|(path, _)| path.clone())
}

/// Appends one timestamped line to the run log. A failing log is switched off rather than
/// failing the run: the log is a record of the work, not part of it.
pub fn log_line(text: &str) {
    let mut log = LOG.lock().unwrap_or_else(|poison| poison.into_inner());
    let Some((path, file)) = log.as_mut() else {
        return;
    };
    if let Err(err) = writeln!(file, "{} {text}", utc_timestamp("%H:%M:%S")) {
        eprintln!(
            "warning: writing the log {} failed ({err}); logging disabled",
            path.display()
        );
        *log = None;
    }
}
