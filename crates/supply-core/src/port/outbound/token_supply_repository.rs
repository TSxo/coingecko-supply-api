use crate::domain::TokenSupply;
use crate::port::SupplyError;

/// Stores the current token supply and reads it back.
pub trait TokenSupplyRepository: Send + Sync {
    /// Stores `supply` as the current supply, replacing any previous one.
    ///
    /// # Errors
    ///
    /// Returns [`SupplyError::Storage`] if the data could not be stored.
    fn store(&self, supply: TokenSupply) -> impl Future<Output = Result<(), SupplyError>> + Send;

    /// Returns the current supply, or `None` if none has been stored yet.
    ///
    /// # Errors
    ///
    /// Returns [`SupplyError::Storage`] if the data could not be read.
    fn get_current(&self) -> impl Future<Output = Result<Option<TokenSupply>, SupplyError>> + Send;
}
