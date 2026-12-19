/// A check that is about to start.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckRequest {
    id: CheckId,
    args: Vec<String>,
    scope: CheckScope,
}

/// Tells a check from the ones before it, so that a late answer is ignored.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CheckId(u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CheckScope {
    /// Only which steps there are, so that the plan has rows before the first check.
    ListOnly,
    /// And what each of them would do.
    DryRun,
}

impl CheckId {
    #[must_use]
    pub fn next(self) -> Self {
        Self(self.0 + 1)
    }
}

impl CheckRequest {
    #[must_use]
    pub fn new(id: CheckId, args: Vec<String>, scope: CheckScope) -> Self {
        Self { id, args, scope }
    }

    #[must_use]
    pub fn id(&self) -> CheckId {
        self.id
    }

    #[must_use]
    pub fn args(&self) -> &[String] {
        &self.args
    }

    #[must_use]
    pub fn scope(&self) -> CheckScope {
        self.scope
    }
}
