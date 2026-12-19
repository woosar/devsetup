use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// Lets a screen stop the run it started; the run checks it before each step. Clones share
/// the same state, and each run gets its own token.
#[derive(Debug, Clone, Default)]
pub struct CancelToken(Arc<AtomicBool>);

impl CancelToken {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn cancel(&self) {
        self.0.store(true, Ordering::SeqCst);
    }

    pub fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::SeqCst)
    }
}
