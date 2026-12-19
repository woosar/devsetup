use std::path::{Path, PathBuf};

use crate::context::Context;
use crate::programs::CommandOutput;

/// How to run node-side commands for the active manager.
#[derive(Debug, Clone)]
pub enum Runner {
    Direct,
    Mise,
    Nvm(PathBuf),
}

impl Runner {
    pub fn run(&self, ctx: &Context, command: &str) -> Option<CommandOutput> {
        let parts: Vec<&str> = command.split_whitespace().collect();
        match self {
            Runner::Direct => ctx.capture(parts[0], &parts[1..]),
            Runner::Mise => {
                let mut args = vec!["exec", "--"];
                args.extend(&parts);
                ctx.capture("mise", &args)
            }
            Runner::Nvm(dir) => nvm_shell(
                ctx,
                dir,
                &format!("nvm use --silent default >/dev/null; {command}"),
            ),
        }
    }
}

/// Runs a bash snippet with nvm loaded (nvm is a shell function, not a program).
pub fn nvm_shell(ctx: &Context, dir: &Path, script: &str) -> Option<CommandOutput> {
    let full = format!(
        "export NVM_DIR=\"{}\"; . \"$NVM_DIR/nvm.sh\" >/dev/null 2>&1; {script}",
        dir.display()
    );
    ctx.capture("bash", &["-c", &full])
}
