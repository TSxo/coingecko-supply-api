//! The composition root.
//!
//! [`run`] loads the configuration, sets up [`telemetry`], and wires the core
//! service to its adapters, then runs until Ctrl+C or SIGTERM. It is the only
//! code that knows every concrete adapter.

mod app;
mod config;
mod environment;
mod shutdown;
pub mod telemetry;

pub use app::run;
