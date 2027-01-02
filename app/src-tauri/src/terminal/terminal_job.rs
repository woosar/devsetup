use std::path::{Path, PathBuf};
use std::process::Command;

use devsetup::{Environment, command_text, new_shell};

/// What runs in the terminal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TerminalJob {
    /// The `devsetup` command with these arguments.
    Run(Vec<String>),
    /// A shell for the user.
    Shell,
}

impl TerminalJob {
    /// The program to start. `app_dir` is the folder of this app, where the installer puts the
    /// `devsetup` command of the same version.
    #[must_use]
    pub fn command(&self, env: &Environment, app_dir: Option<&Path>) -> Command {
        let shell = new_shell(env);
        match self {
            Self::Shell => shell,
            Self::Run(args) => {
                let mut command = Command::new(devsetup_program(app_dir));
                command.args(args).envs(
                    shell
                        .get_envs()
                        .filter_map(|(name, value)| Some((name, value?))),
                );
                command
            }
        }
    }

    /// What the panel calls it.
    #[must_use]
    pub fn title(&self) -> String {
        match self {
            Self::Run(args) => command_text(args),
            Self::Shell => "Shell".into(),
        }
    }
}

/// The command next to the app, or just its name, which is then looked up on the PATH.
fn devsetup_program(app_dir: Option<&Path>) -> PathBuf {
    let name = format!("devsetup{}", std::env::consts::EXE_SUFFIX);
    app_dir
        .map(|dir| dir.join(&name))
        .filter(|file| file.is_file())
        .unwrap_or_else(|| name.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_command_next_to_the_app_comes_first() {
        let dir = tempfile::tempdir().unwrap();
        let name = format!("devsetup{}", std::env::consts::EXE_SUFFIX);
        assert_eq!(devsetup_program(Some(dir.path())), Path::new(&name));
        assert_eq!(devsetup_program(None), Path::new(&name));

        let file = dir.path().join(&name);
        std::fs::write(&file, "").unwrap();
        assert_eq!(devsetup_program(Some(dir.path())), file);
    }

    #[test]
    fn a_run_gets_its_arguments_and_the_path_of_the_shell() {
        let env = Environment::read();
        let job = TerminalJob::Run(vec!["--dry-run".into(), "--plain".into()]);
        let command = job.command(&env, None);
        assert_eq!(
            command.get_args().collect::<Vec<_>>(),
            ["--dry-run", "--plain"]
        );
        assert!(command.get_envs().eq(new_shell(&env).get_envs()));
        assert_eq!(job.title(), "devsetup --dry-run --plain");
    }
}
