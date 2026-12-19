use std::path::{Path, PathBuf};

use crate::programs::{CommandOutput, Programs};

/// How to run node-side commands for the active manager.
#[derive(Debug, Clone)]
pub enum Runner {
    Direct,
    Mise,
    Nvm(PathBuf),
}

impl Runner {
    pub fn run(&self, programs: &Programs, command: &str) -> Option<CommandOutput> {
        let parts: Vec<&str> = command.split_whitespace().collect();
        match self {
            Runner::Direct => programs.capture(parts[0], &parts[1..]),
            Runner::Mise => {
                let mut args = vec!["exec", "--"];
                args.extend(&parts);
                programs.capture("mise", &args)
            }
            Runner::Nvm(dir) => nvm_shell(
                programs,
                dir,
                &format!("nvm use --silent default >/dev/null; {command}"),
            ),
        }
    }
}

/// Runs a bash snippet with nvm loaded (nvm is a shell function, not a program).
pub fn nvm_shell(programs: &Programs, dir: &Path, script: &str) -> Option<CommandOutput> {
    let full = format!(
        "export NVM_DIR=\"{}\"; . \"$NVM_DIR/nvm.sh\" >/dev/null 2>&1; {script}",
        dir.display()
    );
    programs.capture("bash", &["-c", &full])
}
