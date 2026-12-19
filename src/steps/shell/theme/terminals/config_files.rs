use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context as _, Result};

use crate::context::Context;
use crate::output::Status;

pub const TOOL: &str = "terminal theme";

/// Writes each (path, new content) pair that differs, with a backup, and records the result.
pub fn write_files(ctx: &mut Context, files: Result<Vec<(PathBuf, String)>>) -> Result<()> {
    let mut changed = false;
    for (path, content) in files? {
        changed |= write_file(ctx, &path, &content)?;
    }
    let status = match (changed, ctx.dry_run()) {
        (false, _) => Status::UpToDate,
        (true, true) => Status::WouldUpdate,
        (true, false) => Status::Updated,
    };
    if !changed {
        ctx.out.ok("terminal theme is current");
    }
    ctx.out.record(TOOL, status, "", "");
    Ok(())
}

fn write_file(ctx: &Context, path: &Path, content: &str) -> Result<bool> {
    if let Some(parent) = path.parent().filter(|_| !ctx.dry_run()) {
        fs::create_dir_all(parent)
            .with_context(|| format!("cannot create {}", parent.display()))?;
    }
    ctx.write_if_changed(path, content, "terminal theme")
}

pub fn read(path: &Path) -> String {
    fs::read_to_string(path).unwrap_or_default()
}
