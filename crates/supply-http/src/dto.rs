//! The JSON bodies the API returns.
//!
//! They are the API's public contract, kept apart from the domain types so each
//! can change without the other.
mod error_body;
mod supply_response;

pub use error_body::ErrorBody;
pub use supply_response::{FormatError, SupplyResponse};
