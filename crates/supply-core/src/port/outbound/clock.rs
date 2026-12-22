use std::time::SystemTime;

/// Tells the core the current time.
///
/// The core stamps each refresh with this clock, so tests can fix the time
/// instead of reading the system clock.
pub trait Clock: Send + Sync {
    /// The current time.
    fn now(&self) -> SystemTime;
}

/// The system's wall clock, the default for
/// [`TokenSupplyTracker`](crate::service::TokenSupplyTracker).
///
/// It lives in the core, not in an adapter, because it needs only `std`.
#[derive(Debug, Clone, Copy, Default)]
pub struct SystemClock;

impl Clock for SystemClock {
    fn now(&self) -> SystemTime {
        SystemTime::now()
    }
}
