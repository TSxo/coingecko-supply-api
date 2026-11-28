//! HTTP adapter tests.
//!
//! Most tests drive the router in-process with `tower::ServiceExt::oneshot`;
//! `socket` keeps a few tests that go over a real TCP connection.

mod common;
mod metrics;
mod middleware;
mod openapi;
mod routes;
mod socket;
