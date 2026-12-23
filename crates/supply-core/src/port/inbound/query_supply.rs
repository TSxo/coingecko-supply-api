use crate::domain::TokenSupply;
use crate::port::SupplyError;

/// Reads the stored supply. The HTTP adapter drives this port on each request.
pub trait QuerySupply: Send + Sync {
    /// Returns the current token supply.
    ///
    /// # Errors
    ///
    /// Returns [`SupplyError::NotReady`] if no supply has been recorded yet,
    /// or [`SupplyError::Storage`] if it could not be read.
    fn current(&self) -> impl Future<Output = Result<TokenSupply, SupplyError>> + Send;
}
