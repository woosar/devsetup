use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;

use crate::output::{Output, OutputTarget};
use crate::programs::Programs;
use crate::system::{Environment, Platform};

/// The user's shell, not started yet: PowerShell on Windows, the login shell elsewhere. Its
/// PATH has what was installed since this program started.
#[must_use]
pub fn new_shell(env: &Environment) -> Command {
    let mut programs = Programs::new(Arc::new(Output::new(OutputTarget::Console)), env.clone());
    // Without steps for this system there is nothing new on the PATH either.
    if let Ok(platform) = Platform::detect(env) {
        programs.refresh_path(&platform);
    }
    let shell = if cfg!(windows) {
        programs
            .find("pwsh")
            .unwrap_or_else(|| PathBuf::from("powershell"))
    } else {
        env.shell().map_or_else(|| "sh".into(), PathBuf::from)
    };
    let mut command = programs.interactive(&shell);
    if let Some(path) = with_inherited(&command, env) {
        command.env("PATH", path);
    }
    command
}

/// The PATH of `command`, followed by what only this program's own PATH has. In WSL those are
/// the Windows programs, which the steps must not see but the user wants.
fn with_inherited(command: &Command, env: &Environment) -> Option<OsString> {
    let refreshed = command
        .get_envs()
        .find(|(name, _)| *name == "PATH")
        .and_then(|(_, path)| path)?;
    let first: Vec<PathBuf> = std::env::split_paths(refreshed).collect();
    let rest = std::env::split_paths(env.search_path().unwrap_or_default())
        .filter(|dir| *dir != Path::new("") && !first.contains(dir));
    std::env::join_paths(first.iter().cloned().chain(rest)).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::system::scratch_dir;

    #[cfg(target_os = "linux")]
    #[test]
    fn the_login_shell_finds_new_tools_and_keeps_the_old_path() {
        let home = scratch_dir("shell-test").unwrap();
        let tools = home.path().join(".cargo/bin");
        std::fs::create_dir_all(&tools).unwrap();
        let env = Environment::from_iter([
            ("HOME", home.path().as_os_str()),
            ("SHELL", "/bin/zsh".as_ref()),
            ("PATH", "/usr/bin:/mnt/c/Windows".as_ref()),
        ]);

        let shell = new_shell(&env);
        assert_eq!(shell.get_program(), "/bin/zsh");
        let path = shell
            .get_envs()
            .find(|(name, _)| *name == "PATH")
            .and_then(|(_, path)| path)
            .unwrap();
        let dirs: Vec<PathBuf> = std::env::split_paths(path).collect();
        assert_eq!(dirs, [tools, "/usr/bin".into(), "/mnt/c/Windows".into()]);
    }

    #[test]
    fn a_path_that_was_not_refreshed_is_inherited() {
        assert_eq!(
            with_inherited(&Command::new("sh"), &Environment::default()),
            None
        );
    }
}
