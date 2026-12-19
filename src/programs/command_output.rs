/// The result of running an external program to completion.
#[derive(Debug, Clone)]
pub struct CommandOutput {
    pub code: i32,
    /// Empty when the output went straight to the terminal.
    pub stdout: String,
    pub stderr: String,
}

impl CommandOutput {
    pub fn success(&self) -> bool {
        self.code == 0
    }

    /// stdout followed by stderr, for tools that report on either.
    pub fn combined(&self) -> String {
        format!("{}\n{}", self.stdout, self.stderr)
    }
}
