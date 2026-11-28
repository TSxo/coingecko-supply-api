use thiserror::Error;

/// A boxed error from an upstream system, kept as the source of a
/// [`SupplyError::Upstream`].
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

    /// Data was inconsistent or violated a domain rule, for example excluded
    /// balances that exceed the total supply.
    #[error("invalid data: {0}")]
    InvalidData(String),

    /// The supply could not be stored or read.
    #[error("storage failed: {0}")]
    Storage(String),
}

impl SupplyError {
    /// Wraps any upstream error as [`SupplyError::Upstream`].
    pub fn upstream<E>(error: E) -> Self
    where
        E: std::error::Error + Send + Sync + 'static,
    {
        Self::Upstream(Box::new(error))
    }
}
