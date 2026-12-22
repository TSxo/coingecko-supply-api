//! The inbound HTTP adapter: the public API, built with Axum.
//!
//! This crate owns everything HTTP: routing, middleware, JSON, and status
//! codes. Everything else is the core service's job. It depends on the core
//! only through [`QuerySupply`](supply_core::port::inbound::QuerySupply), so it
//! can read the supply but never trigger a refresh.
//!
//! [`router`] builds the routes and [`middleware`] around a service, with no
//! socket, so tests can drive it in-process. Binding a socket and shutting down
//! belong to the binary, which reads the address from [`ServerConfig`].
//! [`openapi`] describes the routes.

mod config;
mod dto;
mod error;
pub mod middleware;
pub mod openapi;
mod route;
mod router;
mod state;

pub use config::ServerConfig;
pub use middleware::{HTTP_REQUEST_DURATION_BUCKETS, HTTP_REQUEST_DURATION_SECONDS};
pub use router::router;
