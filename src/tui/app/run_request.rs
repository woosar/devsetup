use crate::step::Step;

/// A run that is about to start.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunRequest {
    args: Vec<String>,
    /// The steps it should report, shown until it does.
    expected: Vec<Step>,
}

impl RunRequest {
    #[must_use]
    pub fn new(args: Vec<String>, expected: Vec<Step>) -> Self {
        Self { args, expected }
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.expected.is_empty()
    }

    /// The arguments and the expected steps.
    #[must_use]
    pub fn into_parts(self) -> (Vec<String>, Vec<Step>) {
        (self.args, self.expected)
    }
}
