use serde::Serialize;
use utoipa::ToSchema;

/// The JSON body of every error response: `{"error": "<message>"}`.
#[derive(Serialize, Debug, ToSchema)]
pub struct ErrorBody {
    /// A short message that is safe to show to callers.
    #[schema(example = "token supply is not available yet")]
    pub error: String,
}

impl ErrorBody {
    /// Creates an error body with `message`.
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            error: message.into(),
        }
    }
}
