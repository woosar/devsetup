use std::path::PathBuf;

use crate::context::Context;
use crate::programs::Programs;

pub fn local_app_data(ctx: &Context) -> PathBuf {
    std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| ctx.platform.home().join(r"AppData\Local"))
}

/// `%LOCALAPPDATA%` of the Windows user as a WSL path. The Windows folders are not on the
/// search PATH under WSL (see `Programs::refresh_path`), so cmd.exe is called by its full path.
pub fn wsl_local_app_data(programs: &Programs) -> Option<PathBuf> {
    let windows = programs
        .capture(
            "/mnt/c/Windows/System32/cmd.exe",
            &["/d", "/c", "echo %LOCALAPPDATA%"],
        )
        .filter(|run| run.success())?;
    let windows = windows
        .stdout
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty() && !line.contains('%'))?
        .to_string();
    let linux = programs
        .capture("wslpath", &["-u", &windows])
        .filter(|run| run.success())?;
    Some(PathBuf::from(linux.stdout.trim())).filter(|path| path.is_dir())
}
