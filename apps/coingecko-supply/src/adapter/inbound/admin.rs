//! A second HTTP listener, for operators, that serves Prometheus metrics at
//! `/metrics`.
//!
//! It binds its own port, so metrics are never exposed on the public port that
//! CoinGecko polls.

mod config;
mod server;

pub use config::AdminConfig;
pub use server::{AdminServer, router};
