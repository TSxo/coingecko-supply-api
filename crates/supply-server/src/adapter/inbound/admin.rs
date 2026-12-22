//! The router for operators, which serves Prometheus metrics at `/metrics`.
//!
//! It is served on its own listener and port, so metrics are never exposed on
//! the public port that CoinGecko polls.

mod config;
mod router;

pub use config::AdminConfig;
pub use router::router;
