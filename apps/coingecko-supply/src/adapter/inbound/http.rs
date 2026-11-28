//! The public HTTP API, served with Axum.
//!
//! This adapter owns everything HTTP: routing, middleware, JSON, and status
//! codes. Everything else is the core service's job.
//!
//! [`router`] builds the routes and [`middleware`] around a service, with no
//! socket, so tests can drive it in-process. [`HttpServer`] binds it to
//! the address in [`ServerConfig`] and serves it until shutdown. [`openapi`]
//! describes the routes.

mod config;
mod dto;
mod error;
pub mod middleware;
pub mod openapi;
mod route;
mod router;
mod server;
mod state;

pub use config::ServerConfig;
pub use middleware::{HTTP_REQUEST_DURATION_BUCKETS, HTTP_REQUEST_DURATION_SECONDS};
pub use router::router;
pub use server::HttpServer;
