use crate::domain::{SupplyError, TokenSupply};

/// The use cases the core exposes for token supply.
///
/// Driving adapters call these: the worker refreshes the supply on a timer, and
/// the HTTP adapter reads the current supply on each request.
pub trait TokenSupplyService: Send + Sync {
    /// Reads the token's latest supply, derives the circulating supply, and
    /// stores and returns the result.
    ///
    /// # Errors
    ///
    /// Returns [`SupplyError::Upstream`] if the data could not be read,
    /// [`SupplyError::InvalidData`] if it is inconsistent, or
    /// [`SupplyError::Storage`] if it could not be stored. On any error the
    /// stored supply is left unchanged.
    fn refresh(&self) -> impl Future<Output = Result<TokenSupply, SupplyError>> + Send;

    /// Returns the current token supply.
    ///
    /// # Errors
    ///
    /// Returns [`SupplyError::NotReady`] if no supply has been recorded yet,
    /// or [`SupplyError::Storage`] if it could not be read.
    fn current(&self) -> impl Future<Output = Result<TokenSupply, SupplyError>> + Send;
}
