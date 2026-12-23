//! The adapters that connect the core to the outside world.
//!
//! Inbound adapters drive the core through its inbound ports, and outbound
//! adapters implement its outbound ports. Each adapter owns its configuration
//! type.

pub mod inbound;
pub mod outbound;
