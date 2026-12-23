//! HTTP adapter tests.
//!
//! Every test drives the router in-process with `tower::ServiceExt::oneshot`.
//! The tests over a real TCP socket live with the binary, in `supply-server`,
//! because binding and shutdown belong to it.

mod common;
mod metrics;
mod middleware;
mod openapi;
mod routes;
