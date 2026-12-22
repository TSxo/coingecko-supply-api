use alloy_primitives::Address;

use crate::domain::Token;
use crate::port::SupplyError;

/// Reads a token's metadata from an external source, such as the chain.
pub trait TokenMetadataProvider: Send + Sync {
    /// Fetches the name, symbol, and decimals of the token at `token_address`.
    ///
    /// # Errors
    ///
    /// Returns [`SupplyError::Upstream`] if the data could not be retrieved, or
    /// [`SupplyError::InvalidData`] if it does not describe a valid token.
    fn fetch_token_metadata(
        &self,
        token_address: Address,
    ) -> impl Future<Output = Result<Token, SupplyError>> + Send;
}
