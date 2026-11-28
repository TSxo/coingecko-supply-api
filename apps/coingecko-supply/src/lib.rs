//! The CoinGecko supply API: the adapters around [`supply_core`] and the
//! composition root that wires them together.
//!
//! - [`adapter`] holds the inbound adapters (HTTP, the refresh worker, and the
//!   admin metrics listener) and the outbound adapters (the blockchain and
//!   in-memory storage).
//! - [`bootstrap`] loads the configuration and wires everything together.

pub mod adapter;
pub mod bootstrap;
