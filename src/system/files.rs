use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{Context as _, Result};

/// Deletes a file about to be replaced. Opening it for writing is not enough: files from
/// release archives are often read-only (e.g. mode 555 after a manual `unzip`), and only the
/// directory's permissions decide whether the file may be removed and recreated.
pub fn remove_existing(path: &Path) -> Result<()> {
    let Ok(metadata) = fs::symlink_metadata(path) else {
        return Ok(());
    };
    if metadata.permissions().readonly() {
        // Windows refuses to delete read-only files; Unix ignores this for deletion.
        let mut permissions = metadata.permissions();
        #[allow(clippy::permissions_set_readonly_false)]
        permissions.set_readonly(false);
        let _ = fs::set_permissions(path, permissions);
    }
    fs::remove_file(path).with_context(|| format!("cannot replace {}", path.display()))
}

/// Copies `source` to `destination` and marks it executable.
pub fn install_executable(source: &Path, destination: &Path) -> Result<()> {
    if let Some(parent) = destination.parent() {
        fs::create_dir_all(parent)?;
    }
    // Copy to a temporary name and rename, so a running binary is never half-overwritten.
    let staging = destination.with_extension("devsetup-new");
    fs::copy(source, &staging).with_context(|| format!("cannot write {}", staging.display()))?;
    make_executable(&staging)?;
    remove_existing(destination)?;
    fs::rename(&staging, destination)
        .with_context(|| format!("cannot replace {}", destination.display()))?;
    Ok(())
}

#[cfg(unix)]
pub fn make_executable(path: &Path) -> Result<()> {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path, fs::Permissions::from_mode(0o755))
        .with_context(|| format!("cannot chmod {}", path.display()))
}

#[cfg(not(unix))]
pub fn make_executable(_path: &Path) -> Result<()> {
    Ok(())
}

#[cfg(unix)]
pub fn set_mode(path: &Path, mode: u32) -> Result<()> {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path, fs::Permissions::from_mode(mode))
        .with_context(|| format!("cannot chmod {}", path.display()))
}

#[cfg(not(unix))]
pub fn set_mode(_path: &Path, _mode: u32) -> Result<()> {
    Ok(())
}

/// A fresh scratch directory for downloads, removed by the caller via `remove_dir_all`.
pub fn temp_dir(label: &str) -> Result<PathBuf> {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or(0);
    let dir = std::env::temp_dir().join(format!("devsetup-{label}-{}-{nanos}", std::process::id()));
    fs::create_dir_all(&dir).with_context(|| format!("cannot create {}", dir.display()))?;
    Ok(dir)
}

/// The folder a winget package installed a program into: the exe's own folder, or its
/// parent when the exe sits in a `bin`/`cmd` shim folder (`Git\cmd\git.exe` -> `Git`).
pub fn install_root(program: &Path) -> Option<PathBuf> {
    let dir = program.parent()?;
    let shim = dir
        .file_name()
        .is_some_and(|name| name.eq_ignore_ascii_case("bin") || name.eq_ignore_ascii_case("cmd"));
    if shim {
        dir.parent().map(Path::to_path_buf)
    } else {
        Some(dir.to_path_buf())
    }
}

/// Whether a Linux binary belongs to the system package manager (as opposed to `/usr/local`
/// or the home directory).
pub fn system_owned(path: &Path) -> bool {
    path.starts_with("/usr/") && !path.starts_with("/usr/local/")
        || path.starts_with("/bin/")
        || path.starts_with("/sbin/")
}
