use std::ffi::OsString;
use std::path::{Path, PathBuf};

use anyhow::Result;

use crate::context::Context;
use crate::programs::CommandOutput;
use crate::system::Version;

/// Finding and running programs.
impl Context {
    /// Where a program is on the search PATH.
    #[must_use]
    pub fn find(&self, program: &str) -> Option<PathBuf> {
        self.programs.find(program)
    }

    /// The first version in the output of `program args`.
    #[must_use]
    pub fn tool_version(&self, program: &str, args: &[&str]) -> Option<Version> {
        self.programs.tool_version(program, args)
    }

    /// Runs a program quietly. `None` if it cannot be started.
    pub fn capture(&self, program: &str, args: &[&str]) -> Option<CommandOutput> {
        self.programs.capture(program, args)
    }

    /// Announces and runs a program that asks nothing, showing its output live.
    pub fn run_logged(&self, program: &str, args: &[&str]) -> Result<CommandOutput> {
        self.programs.run_logged(&self.out, program, args)
    }

    /// Runs a program that may ask something, showing its output live.
    pub fn run_attached(&self, program: &str, args: &[&str]) -> Result<CommandOutput> {
        self.programs.run_attached(program, args)
    }

    /// Like `run_attached`, with more environment variables.
    pub fn run_attached_with_env(
        &self,
        program: &str,
        args: &[&str],
        env: &[(&str, &str)],
    ) -> Result<CommandOutput> {
        self.programs.run_attached_with_env(program, args, env)
    }

    /// Sets a variable for every program started from now on.
    pub fn set_program_env(&mut self, key: &str, value: &str) {
        self.programs.set_env(key, value);
    }

    /// Finds programs that were installed since the run started.
    pub fn refresh_path(&mut self) {
        self.programs.refresh_path(&self.platform);
    }

    /// Whether devsetup runs as root on Linux.
    #[must_use]
    pub fn is_root(&self) -> bool {
        self.programs.is_root()
    }

    /// Whether devsetup runs with admin rights on Windows.
    #[must_use]
    pub fn is_elevated(&self) -> bool {
        self.programs.is_elevated()
    }

    /// Windows: the programs that run from `dir`, which installers can't replace.
    #[must_use]
    pub fn busy_programs(&self, dir: &Path) -> String {
        self.programs.busy_programs(dir)
    }

    /// Expands the `%NAME%` references of a Windows PATH.
    #[must_use]
    pub fn expand_windows_vars(&self, text: &str) -> OsString {
        self.programs.expand_windows_vars(text)
    }
}
