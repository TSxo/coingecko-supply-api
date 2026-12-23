//! The interfaces between the core and the outside world.
//!
//! Following the ports and adapters (hexagonal) pattern, inbound ports are what
//! the core offers to its drivers, and outbound ports are what the core needs
//! from external systems.
//!
//! Every port returns [`SupplyError`], so adapters can map failures without
//! knowing each other's error types. Failures from outside the core keep their
//! cause as a [`BoxError`], so the core never names an adapter's error type.
//!
//! Every port is `Send + Sync` and returns `Send` futures, because the service
//! and its adapters are shared between tasks on a multi-threaded runtime.

mod error;
pub mod inbound;
pub mod outbound;

pub use error::{BoxError, SupplyError};
