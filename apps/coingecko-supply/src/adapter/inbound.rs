//! The adapters that drive the core.
//!
//! The HTTP server calls it on each request and the worker on a timer. The
//! admin listener serves metrics to operators.

pub mod admin;
pub mod http;
pub mod worker;
