use std::sync::Arc;

/// Shared state for every handler.
pub struct AppState<T> {
    /// The token supply service.
    pub service: Arc<T>,
}

impl<T> AppState<T> {
    /// Creates the shared state.
    pub const fn new(service: Arc<T>) -> Self {
        Self { service }
    }
}

// Implemented by hand: deriving `Clone` would require `T: Clone`, but only the
// `Arc` is cloned.
impl<T> Clone for AppState<T> {
    fn clone(&self) -> Self {
        Self {
            service: Arc::clone(&self.service),
        }
    }
}
