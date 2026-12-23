use alloy_primitives::Address;

use crate::domain::{SupplySnapshot, Token};
use crate::port::SupplyError;

/// Reads raw supply data for a token from an external source, such as the
/// chain.
///
/// Implementations only read: the core service derives the circulating supply
/// from the snapshot, so the rule lives in one place and can be tested without
/// a blockchain.
pub trait TokenSupplyProvider: Send + Sync {
    /// Reads the token's total supply and the balance of each of `holders`,
    /// all at the same block.
    ///
    /// The snapshot holds exactly one balance per holder, in any order.
    ///
    /// # Errors
    ///
    /// Returns [`SupplyError::Upstream`] if the data could not be read.
    fn fetch_snapshot(
        &self,
        token: &Token,
        holders: &[Address],
    ) -> impl Future<Output = Result<SupplySnapshot, SupplyError>> + Send;
}
