//! The adapters that store the current supply.
//!
//! [`InMemoryTokenSupplyRepository`] keeps only the latest supply. Each replica
//! refreshes on its own, so nothing needs to be shared or persisted across
//! restarts.

mod in_memory_token_supply_repository;

pub use in_memory_token_supply_repository::InMemoryTokenSupplyRepository;
