use alloy_primitives::{Address, U256};
use thiserror::Error;

use super::Token;

/// A domain rule that some data broke.
///
/// Each of these would otherwise publish a wrong number, or none at all, so
/// the data is rejected when it reaches the domain.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum InvalidData {
    /// A token has more decimals than [`Token::MAX_DECIMALS`].
    #[error(
        "token {token} reports {decimals} decimals, more than the {max} a U256 can hold",
        max = Token::MAX_DECIMALS
    )]
    TooManyDecimals {
        /// The token's address.
        token: Address,

        /// The decimals it reports.
        decimals: u8,
    },

    /// An address is excluded from the circulating supply more than once.
    #[error("excluded source address {address} is listed more than once")]
    DuplicateSource {
        /// The repeated address.
        address: Address,
    },

    /// A snapshot does not hold exactly one balance for each excluded source.
    #[error("expected one balance for each of {expected:?}, received balances for {received:?}")]
    BalancesMismatch {
        /// The addresses of the excluded sources, sorted.
        expected: Vec<Address>,

        /// The addresses the snapshot holds balances for, sorted.
        received: Vec<Address>,
    },

    /// The excluded balances add up to more than a `U256` holds.
    #[error("excluded balances overflow")]
    ExcludedOverflow,

    /// The excluded balances add up to more than the total supply.
    #[error("excluded balances ({excluded}) exceed the total supply ({total}) at block {block}")]
    ExcludedExceedsTotal {
        /// The sum of the excluded balances, in base units.
        excluded: U256,

        /// The total supply, in base units.
        total: U256,

        /// The block both were read at.
        block: u64,
    },

    /// The circulating supply is more than the total supply.
    #[error("circulating supply ({circulating}) exceeds the total supply ({total})")]
    CirculatingExceedsTotal {
        /// The circulating supply, in base units.
        circulating: U256,

        /// The total supply, in base units.
        total: U256,
    },
}
