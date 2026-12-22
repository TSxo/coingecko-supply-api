//! A background worker that refreshes the supply on a timer.
//!
//! [`TokenSupplyWorker`] drives the core just as the HTTP adapter does, but on
//! the interval in [`WorkerConfig`] instead of on each request, and records
//! the outcome of each refresh as Prometheus metrics.

mod config;
mod metrics;
mod token_supply_worker;

pub use config::WorkerConfig;
pub use metrics::{SUPPLY_REFRESH_DURATION_BUCKETS, SUPPLY_REFRESH_DURATION_SECONDS};
pub use token_supply_worker::TokenSupplyWorker;
