use alloy_primitives::{Address, U256};

/// Raw supply data for one token, all read at the same block.
///
/// Outbound providers return this, and the core service derives the
/// circulating supply from it. Reading every value at one block keeps the total
/// and the balances consistent with each other.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SupplySnapshot {
    /// The block at which every value was read.
    pub block_number: u64,

    /// The token's total supply, in base units.
    pub total_supply: U256,

    /// The balance of each requested address, in base units, in any order.
    pub balances: Vec<(Address, U256)>,
}
