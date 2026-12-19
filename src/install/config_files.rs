use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context as _, Result};

use crate::context::Context;
use crate::output::Status;
use crate::system::{same_text, utc_timestamp};

impl Context {
    /// Copies `path` to `path.bak-<timestamp>` and says so.
    fn backup_file(&self, path: &Path, reason: &str) -> Result<()> {
        if !path.is_file() {
            return Ok(());
        }
        // Several edits can hit one file within a second; never let a later backup overwrite
        // an earlier one, which may hold the user's original.
        let stem = format!("{}.bak-{}", path.display(), utc_timestamp("%Y%m%d%H%M%S"));
        let mut backup = PathBuf::from(&stem);
        let mut suffix = 1;
        while backup.exists() {
            backup = PathBuf::from(format!("{stem}-{suffix}"));
            suffix += 1;
        }
        fs::copy(path, &backup).with_context(|| format!("cannot back up {}", path.display()))?;
        self.out.info(&format!(
            "backed up {} -> {} ({reason})",
            path.display(),
            backup.display()
        ));
        Ok(())
    }

    /// With `--no-config`, announces that a config part is skipped and returns true.
    pub fn skip_config(&mut self, tool: &str, what: &str) -> bool {
        if self.args.manages_config_files() {
            return false;
        }
        self.out
            .skip(&format!("{what}: left untouched (--no-config)"));
        self.out.record(tool, Status::Skipped, "", "--no-config");
        true
    }

    /// Makes `path` hold the bundled `content` exactly: writes it when missing, leaves an
    /// identical file alone, and replaces a different one after backing it up. The bundled
    /// configs are the source of truth; to keep a local change, put it into the bundle.
    pub fn ensure_file(&mut self, tool: &str, path: &Path, content: &str) -> Result<()> {
        if self.skip_config(tool, &path.display().to_string()) {
            return Ok(());
        }
        let existing = fs::read_to_string(path).ok();
        match existing {
            Some(current) if same_text(&current, content) => {
                self.out.ok(&format!("{} is current", path.display()));
                self.out
                    .record(tool, Status::UpToDate, "", &path.display().to_string());
            }
            existing => {
                let status = if existing.is_some() {
                    Status::Updated
                } else {
                    Status::Installed
                };
                if self.dry_run() {
                    self.out.act(&format!("would write {}", path.display()));
                    let would = if existing.is_some() {
                        Status::WouldUpdate
                    } else {
                        Status::WouldInstall
                    };
                    self.out
                        .record(tool, would, "", &path.display().to_string());
                    return Ok(());
                }
                if existing.is_some() {
                    self.out.info(&format!(
                        "{} differs from the bundled version; replacing it",
                        path.display()
                    ));
                    self.backup_file(path, "replaced by the bundled version")?;
                }
                if let Some(parent) = path.parent() {
                    fs::create_dir_all(parent)
                        .with_context(|| format!("cannot create {}", parent.display()))?;
                }
                fs::write(path, content)
                    .with_context(|| format!("cannot write {}", path.display()))?;
                self.out.ok(&format!("wrote {}", path.display()));
                self.out
                    .record(tool, status, "", &path.display().to_string());
            }
        }
        Ok(())
    }

    /// Writes `new` to `path` if it differs, backing up the old version first. Returns whether
    /// anything changed (or would change, in a dry run).
    pub fn write_if_changed(&self, path: &Path, new: &str, reason: &str) -> Result<bool> {
        let old = fs::read_to_string(path).unwrap_or_default();
        if old == new {
            return Ok(false);
        }
        if self.dry_run() {
            self.out
                .act(&format!("would update {} ({reason})", path.display()));
            return Ok(true);
        }
        self.backup_file(path, reason)?;
        fs::write(path, new).with_context(|| format!("cannot write {}", path.display()))?;
        self.out
            .ok(&format!("updated {} ({reason})", path.display()));
        Ok(true)
    }
}
