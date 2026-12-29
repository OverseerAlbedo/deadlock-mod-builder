use crate::{CoreError, Result};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

#[derive(Clone, Debug, Default)]
pub struct CancellationToken(Arc<AtomicBool>);

impl CancellationToken {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn cancel(&self) {
        self.0.store(true, Ordering::Release);
    }
    pub fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::Acquire)
    }
    pub fn check(&self) -> Result<()> {
        if self.is_cancelled() {
            Err(CoreError::Cancelled)
        } else {
            Ok(())
        }
    }
    /// What a step that failed with `error` answers: `Cancelled` once this
    /// token is, so that a step stopped on its way never names its own failure
    /// as the reason; else `error`.
    pub fn cancelled_or(&self, error: CoreError) -> CoreError {
        self.check().err().unwrap_or(error)
    }
}
