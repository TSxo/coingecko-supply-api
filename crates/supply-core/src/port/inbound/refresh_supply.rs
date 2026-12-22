use crate::domain::TokenSupply;
use crate::port::SupplyError;

/// Refreshes the stored supply. The worker drives this port on a timer.
pub trait RefreshSupply: Send + Sync {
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
}
