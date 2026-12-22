//! The adapters that drive the core.
//!
//! A [`listener::Listener`] serves [`supply_http::router`], which reads the
//! supply on each request, and the worker refreshes it on a timer. A second
//! listener serves the admin router's metrics to operators.

pub mod admin;
pub mod listener;
pub mod worker;
