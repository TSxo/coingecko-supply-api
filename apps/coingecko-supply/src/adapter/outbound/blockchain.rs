//! The adapters that read the token from an EVM chain through alloy.
//!
//! [`connect`] builds a [`BlockchainClient`] from [`BlockchainConfig`]: the
//! alloy provider, its retry policy, and the read timeout, after checking the
//! RPC is on the configured chain. Both adapters share that client.
//! [`BlockchainTokenMetadataProvider`] reads the token's name, symbol, and
//! decimals once at startup, and [`BlockchainTokenSupplyProvider`] reads the
//! total supply and every excluded balance at one pinned block on each refresh.

mod client;
mod config;
mod contracts;
mod token_metadata_provider;
mod token_supply_provider;

pub use client::{BlockchainClient, connect};
pub use config::BlockchainConfig;
pub use token_metadata_provider::BlockchainTokenMetadataProvider;
pub use token_supply_provider::BlockchainTokenSupplyProvider;
