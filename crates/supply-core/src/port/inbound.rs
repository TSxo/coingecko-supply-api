//! The use cases the core offers to driving adapters.
//!
//! The core service implements both ports, but each driver depends only on the
//! one it uses: the HTTP adapter reads through [`QuerySupply`], and the refresh
//! worker writes through [`RefreshSupply`]. So the HTTP adapter cannot trigger
//! a refresh, and the worker cannot serve reads.

mod query_supply;
mod refresh_supply;

pub use query_supply::QuerySupply;
pub use refresh_supply::RefreshSupply;
