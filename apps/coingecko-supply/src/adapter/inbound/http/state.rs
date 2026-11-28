use std::sync::Arc;
use std::time::Duration;

/// Shared state for every handler.
pub struct AppState<T> {
    /// The token supply service.
    pub service: Arc<T>,

    /// How old the stored supply may be before `/readyz` fails.
    pub stale_after: Duration,
}

impl<T> AppState<T> {
    /// Creates the shared state.
    pub const fn new(service: Arc<T>, stale_after: Duration) -> Self {
        Self {
            service,
            stale_after,
        }
    }
}

// Implemented by hand: deriving `Clone` would require `T: Clone`, but only the
// `Arc` is cloned.
impl<T> Clone for AppState<T> {
    fn clone(&self) -> Self {
        Self {
            service: Arc::clone(&self.service),
            stale_after: self.stale_after,
        }
    }
}
