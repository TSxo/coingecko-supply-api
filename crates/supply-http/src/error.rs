use axum::Json;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use supply_core::port::SupplyError;
use thiserror::Error;
use tracing::error;

use super::dto::{ErrorBody, FormatError};

/// Maps a core error to the HTTP status code returned to the caller.
///
/// - No supply recorded yet, or an upstream failure: `503 Service Unavailable`,
///   since a later request may succeed.
/// - Invalid data, a storage failure, or any other error: `500 Internal Server
///   Error`. `SupplyError` is non-exhaustive, so errors added later default to
///   a server error.
#[must_use]
pub const fn status_for(error: &SupplyError) -> StatusCode {
    match error {
        SupplyError::NotReady | SupplyError::Upstream(_) => StatusCode::SERVICE_UNAVAILABLE,
        _ => StatusCode::INTERNAL_SERVER_ERROR,
    }
}

/// An error returned from a handler: either one from the core, or one from
/// this adapter's own work, such as formatting the response.
///
/// The full error is logged; the caller sees only the status code and a
/// generic message, so internal details such as RPC errors are not exposed.
#[derive(Debug, Error)]
pub enum ApiError {
    /// The core returned an error.
    #[error(transparent)]
    Supply(#[from] SupplyError),

    /// The supply could not be written as JSON.
    #[error(transparent)]
    Format(#[from] FormatError),
}

impl ApiError {
    /// The HTTP status code for this error: [`status_for`] for core errors,
    /// and `500 Internal Server Error` for formatting errors.
    #[must_use]
    pub const fn status(&self) -> StatusCode {
        match self {
            Self::Supply(error) => status_for(error),
            Self::Format(_) => StatusCode::INTERNAL_SERVER_ERROR,
        }
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let status = self.status();
        error!(error = %self, status = status.as_u16(), "Request failed");

        let message = match &self {
            Self::Supply(SupplyError::NotReady) => "token supply is not available yet",
            Self::Supply(SupplyError::Upstream(_)) => "token supply is temporarily unavailable",
            _ => "internal server error",
        };

        (status, Json(ErrorBody::new(message))).into_response()
    }
}

#[cfg(test)]
mod tests {
    use supply_core::domain::InvalidData;

    use super::*;

    #[test]
    fn maps_each_variant() {
        let cases = [
            (SupplyError::NotReady, StatusCode::SERVICE_UNAVAILABLE),
            (
                SupplyError::upstream(std::io::Error::other("rpc down")),
                StatusCode::SERVICE_UNAVAILABLE,
            ),
            (
                InvalidData::ExcludedOverflow.into(),
                StatusCode::INTERNAL_SERVER_ERROR,
            ),
            (
                SupplyError::storage(std::io::Error::other("down")),
                StatusCode::INTERNAL_SERVER_ERROR,
            ),
        ];

        for (error, expected) in cases {
            assert_eq!(status_for(&error), expected, "{error}");
        }
    }

    #[test]
    fn a_format_error_is_a_server_error() {
        let error = ApiError::from(FormatError { decimals: 78 });

        assert_eq!(error.status(), StatusCode::INTERNAL_SERVER_ERROR);
    }
}
