//! The implementation of the inbound ports.
//!
//! [`TokenSupplyTracker`] runs each refresh: it reads a snapshot from the
//! supply provider, derives the circulating supply with
//! [`circulating_supply`], and stores the result. A refresh that fails, or
//! whose data is inconsistent, stores nothing, so the last good supply keeps
//! being served. Each refresh is stamped with the core's
//! [`Clock`](crate::port::outbound::Clock).

mod token_supply_tracker;

pub use token_supply_tracker::{TokenSupplyTracker, circulating_supply};
