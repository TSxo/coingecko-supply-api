use axum::Json;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use supply_core::domain::SupplyError;
use tracing::error;

use super::dto::ErrorBody;

/// Maps a domain error to the HTTP status code returned to the caller.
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

/// A [`SupplyError`] returned from a handler.
///
/// The full error is logged; the caller sees only the status code and a
/// generic message, so internal details such as RPC errors are not exposed.
#[derive(Debug)]
pub struct ApiError(pub SupplyError);

impl From<SupplyError> for ApiError {
    fn from(error: SupplyError) -> Self {
        Self(error)
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let status = status_for(&self.0);
        error!(error = %self.0, status = status.as_u16(), "Request failed");

        let message = match self.0 {
            SupplyError::NotReady => "token supply is not available yet",
            SupplyError::Upstream(_) => "token supply is temporarily unavailable",
            _ => "internal server error",
        };

        (status, Json(ErrorBody::new(message))).into_response()
    }
}

#[cfg(test)]
mod tests {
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
                SupplyError::InvalidData("bad".into()),
                StatusCode::INTERNAL_SERVER_ERROR,
            ),
            (
                SupplyError::Storage("down".into()),
                StatusCode::INTERNAL_SERVER_ERROR,
            ),
        ];

        for (error, expected) in cases {
            assert_eq!(status_for(&error), expected, "{error}");
        }
    }
}
