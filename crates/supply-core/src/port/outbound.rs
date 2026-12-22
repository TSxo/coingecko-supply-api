//! What the core needs from external systems.
//!
//! Outbound adapters implement these traits, for example over the blockchain
//! or in memory. [`Clock`] is an outbound port too, so the core never reads the
//! system time directly; [`SystemClock`] is its `std` implementation.

mod clock;
mod token_metadata_provider;
mod token_supply_provider;
mod token_supply_repository;

pub use clock::{Clock, SystemClock};
pub use token_metadata_provider::TokenMetadataProvider;
pub use token_supply_provider::TokenSupplyProvider;
pub use token_supply_repository::TokenSupplyRepository;
