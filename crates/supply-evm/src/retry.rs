use std::time::Duration;

use alloy::transports::layers::{RateLimitRetryPolicy, RetryPolicy};
use alloy::transports::{RpcError, TransportError, TransportErrorKind};

/// Retries rate-limited and transient errors, doubling the wait each time.
///
/// alloy's own [`RateLimitRetryPolicy`] waits the same time before every retry,
/// and gives up at once on a dropped connection or a `502`. This service only
/// reads, so repeating a request is always safe.
#[derive(Debug, Clone)]
pub struct TransientRetryPolicy {
    /// The wait before the first retry.
    pub initial_backoff: Duration,
}

impl RetryPolicy for TransientRetryPolicy {
    fn should_retry(&self, error: &TransportError) -> bool {
        RateLimitRetryPolicy::default().should_retry(error) || is_transient(error)
    }

    fn backoff_hint(&self, error: &TransportError) -> Option<Duration> {
        RateLimitRetryPolicy::default().backoff_hint(error)
    }

    /// The wait the server asked for, or else `initial_backoff` doubled for
    /// each retry already made. `num_retries` counts from one.
    fn backoff_hint_with_retry_count(
        &self,
        error: &TransportError,
        num_retries: u32,
    ) -> Option<Duration> {
        self.backoff_hint(error).or_else(|| {
            let factor = 2_u32.saturating_pow(num_retries.saturating_sub(1));
            Some(self.initial_backoff.saturating_mul(factor))
        })
    }
}

/// Whether `error` is a server error, or a request that got no response, such
/// as a refused or dropped connection, which alloy reports as `Custom`.
const fn is_transient(error: &TransportError) -> bool {
    match error {
        RpcError::Transport(TransportErrorKind::HttpError(error)) => error.status >= 500,
        RpcError::Transport(TransportErrorKind::Custom(_)) => true,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const POLICY: TransientRetryPolicy = TransientRetryPolicy {
        initial_backoff: Duration::from_millis(500),
    };

    fn http(status: u16) -> TransportError {
        TransportErrorKind::http_error(status, String::new())
    }

    #[test]
    fn retries_only_errors_that_may_pass() {
        let cases = [
            ("rate limited", http(429), true),
            ("internal error", http(500), true),
            ("bad gateway", http(502), true),
            ("gateway timeout", http(504), true),
            (
                "dropped connection",
                TransportErrorKind::custom_str("connection reset"),
                true,
            ),
            ("bad request", http(400), false),
            ("bad API key", http(401), false),
        ];

        for (name, error, expected) in cases {
            assert_eq!(POLICY.should_retry(&error), expected, "{name}");
        }
    }

    #[test]
    fn the_wait_doubles_with_each_retry() {
        let waits = [1, 2, 3, 4, 5].map(|retry| {
            POLICY
                .backoff_hint_with_retry_count(&http(502), retry)
                .unwrap()
        });

        assert_eq!(
            waits,
            [500, 1_000, 2_000, 4_000, 8_000].map(Duration::from_millis)
        );
    }

    #[test]
    fn a_wait_the_server_asks_for_comes_first() {
        let asked = Duration::from_secs(7);
        let error =
            TransportErrorKind::http_error_with_retry_after(429, String::new(), Some(asked));

        assert_eq!(POLICY.backoff_hint_with_retry_count(&error, 1), Some(asked));
    }
}
