//! The core of the CoinGecko supply API: the domain types, the ports, and the
//! service that implements the supply use cases.
//!
//! This crate knows nothing about HTTP, the blockchain client, storage, or
//! configuration. Its only dependencies are `alloy-primitives`, for `Address`
//! and `U256`, and `thiserror`. Adapters implement the [outbound
//! ports](port::outbound) and call the [inbound ports](port::inbound).
//!
//! The supply rule is [`circulating_supply`](service::circulating_supply): the
//! total supply less every excluded balance, all read at one block.
//!
//! ```
//! use alloy_primitives::{U256, address};
//! use supply_core::domain::{ExcludedSources, Source, SupplySnapshot};
//! use supply_core::service::circulating_supply;
//!
//! let treasury = address!("0x5FbDB2315678afecb367f032d93F642f64180aa3");
//! let sources = ExcludedSources::new(vec![Source::new("Treasury", treasury)])?;
//!
//! let snapshot = SupplySnapshot {
//!     block_number: 7,
//!     total_supply: U256::from(1_000),
//!     balances: vec![(treasury, U256::from(100))],
//! };
//!
//! assert_eq!(circulating_supply(&snapshot, &sources)?, U256::from(900));
//! # Ok::<(), supply_core::domain::SupplyError>(())
//! ```

pub mod domain;
pub mod port;
pub mod service;
