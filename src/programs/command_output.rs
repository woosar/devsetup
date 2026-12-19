/// The result of running an external program to completion.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandOutput {
    code: i32,
    /// Empty when the output went straight to the terminal.
    stdout: String,
    stderr: String,
}

impl CommandOutput {
    #[must_use]
    pub fn new(code: i32, stdout: String, stderr: String) -> Self {
        Self {
            code,
            stdout,
            stderr,
        }
    }

    /// The exit code; -1 if the program was killed.
    #[must_use]
    pub fn code(&self) -> i32 {
        self.code
    }

    #[must_use]
    pub fn success(&self) -> bool {
        self.code == 0
    }

    #[must_use]
    pub fn stdout(&self) -> &str {
        &self.stdout
    }

    #[must_use]
    pub fn stderr(&self) -> &str {
        &self.stderr
    }

    /// stdout followed by stderr, for tools that report on either.
    #[must_use]
    pub fn combined(&self) -> String {
        format!("{}\n{}", self.stdout, self.stderr)
    }
}
