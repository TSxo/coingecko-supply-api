//! What the core needs from external systems.
//!
//! Outbound adapters implement these traits, for example over the blockchain
//! or in memory.

mod token_metadata_provider;
mod token_supply_provider;
mod token_supply_repository;

pub use token_metadata_provider::TokenMetadataProvider;
pub use token_supply_provider::TokenSupplyProvider;
pub use token_supply_repository::TokenSupplyRepository;
