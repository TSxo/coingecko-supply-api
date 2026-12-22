//! The CoinGecko supply API binary: the composition root, plus the small
//! adapters that need no crate of their own.
//!
//! - [`bootstrap`] loads the configuration and wires [`supply_core`] to every
//!   adapter: [`supply_evm`] and [`supply_http`], and those in [`adapter`].
//! - [`adapter`] holds the listener that serves [`supply_http::router`] and the
//!   admin router, the refresh worker, and the in-memory repository. None of
//!   them brings in a heavy dependency or needs a boundary the compiler must
//!   enforce, so they stay here.

pub mod adapter;
pub mod bootstrap;
