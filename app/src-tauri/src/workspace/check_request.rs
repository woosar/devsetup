/// A listing of the steps, or a check of them, that is about to start.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckRequest {
    id: CheckId,
    args: Vec<String>,
}

/// Tells it from the ones before it, so that a late answer is ignored.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CheckId(u64);

impl CheckId {
    #[must_use]
    pub fn next(self) -> Self {
        Self(self.0 + 1)
    }
}

impl CheckRequest {
    #[must_use]
    pub fn new(id: CheckId, args: Vec<String>) -> Self {
        Self { id, args }
    }

    #[must_use]
    pub fn id(&self) -> CheckId {
        self.id
    }

    #[must_use]
    pub fn args(&self) -> &[String] {
        &self.args
    }
}
