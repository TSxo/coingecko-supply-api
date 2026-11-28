//! The interfaces between the core and the outside world.
//!
//! Following the ports and adapters (hexagonal) pattern, inbound ports are what
//! the core offers to its drivers, and outbound ports are what the core needs
//! from external systems.
//!
//! Every port is `Send + Sync` and returns `Send` futures, because the service
//! and its adapters are shared between tasks on a multi-threaded runtime.

pub mod inbound;
pub mod outbound;
