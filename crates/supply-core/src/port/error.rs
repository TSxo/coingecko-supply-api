use thiserror::Error;

use crate::domain::InvalidData;

/// A boxed error from an external system, kept as the source of a
/// [`SupplyError::Upstream`] or [`SupplyError::Storage`].
pub type BoxError = Box<dyn std::error::Error + Send + Sync + 'static>;

/// Errors returned across the core's ports.
///
/// Adapters translate their own failures into these variants, and driving
/// adapters map them to their protocol, for example to HTTP status codes.
#[derive(Debug, Error)]
#[non_exhaustive]
pub enum SupplyError {
    /// An upstream data source, such as the blockchain RPC, failed or could
    /// not be reached.
    #[error("upstream request failed: {0}")]
    Upstream(#[source] BoxError),

    /// No token supply has been recorded yet.
    #[error("no token supply has been recorded yet")]
    NotReady,

    /// Data broke a domain rule, for example excluded balances that exceed the
    /// total supply.
    #[error("invalid data: {0}")]
    InvalidData(#[from] InvalidData),

    /// The supply could not be stored or read.
    #[error("storage failed: {0}")]
    Storage(#[source] BoxError),

    /// The data was read at an older block than the stored supply, for example
    /// from an RPC node behind a load balancer that lags the others.
    #[error("read block {read}, behind the stored supply's block {stored}")]
    BlockBehind {
        /// The block the stored supply was read at.
        stored: u64,

        /// The block the new data was read at.
        read: u64,
    },
}

impl SupplyError {
    /// Wraps any upstream error as [`SupplyError::Upstream`].
    pub fn upstream<E>(error: E) -> Self
    where
        E: std::error::Error + Send + Sync + 'static,
    {
        Self::Upstream(Box::new(error))
    }

    /// Wraps any storage error as [`SupplyError::Storage`].
    pub fn storage<E>(error: E) -> Self
    where
        E: std::error::Error + Send + Sync + 'static,
    {
        Self::Storage(Box::new(error))
    }
}
