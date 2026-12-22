//! The values the core works with, and the rules they must keep.
//!
//! A [`Token`] is the ERC-20 being reported, and [`ExcludedSources`] lists the
//! addresses, such as a treasury, whose balances are not circulating. A
//! provider reads a [`SupplySnapshot`] of raw balances at one block, and the
//! service turns it into the [`TokenSupply`] that the adapters serve. Amounts
//! are `U256` base units throughout; formatting belongs to the adapters.
//!
//! Data that breaks a rule is rejected with [`InvalidData`], which names the
//! rule.

mod invalid_data;
mod source;
mod supply_snapshot;
mod token;
mod token_supply;

pub use invalid_data::InvalidData;
pub use source::{ExcludedSources, Source};
pub use supply_snapshot::SupplySnapshot;
pub use token::Token;
pub use token_supply::TokenSupply;
