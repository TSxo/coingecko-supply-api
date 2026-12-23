use std::time::Duration;

use tokio_util::sync::CancellationToken;
use tracing::{info, warn};

/// Returns a token that is cancelled on Ctrl+C or, on Unix, SIGTERM.
///
/// Containers are stopped with SIGTERM, so both signals start the same
/// graceful shutdown: the HTTP server stops accepting connections and finishes
/// in-flight requests, and the worker stops after any refresh in progress.
#[must_use]
pub fn shutdown_on_signal() -> CancellationToken {
    let token = CancellationToken::new();
    let cancel = token.clone();

    tokio::spawn(async move {
        wait_for_signal().await;
        cancel.cancel();
    });

    token
}

/// Runs `work` to completion, unless it is still running `deadline` after
/// `shutdown` is cancelled, in which case it is dropped and `None` returned.
///
/// The deadline starts at cancellation, not when `work` starts, so a long-lived
/// server is never cut short while it is serving.
pub async fn finish_within<T>(
    work: impl Future<Output = T>,
    shutdown: &CancellationToken,
    deadline: Duration,
) -> Option<T> {
    tokio::select! {
        output = work => Some(output),
        () = async {
            shutdown.cancelled().await;
            tokio::time::sleep(deadline).await;
        } => None,
    }
}

async fn wait_for_signal() {
    let ctrl_c = async {
        if let Err(e) = tokio::signal::ctrl_c().await {
            warn!(error = %e, "Failed to listen for Ctrl+C");
            std::future::pending::<()>().await;
        }
    };

    #[cfg(unix)]
    let terminate = async {
        use tokio::signal::unix::{SignalKind, signal};

        match signal(SignalKind::terminate()) {
            Ok(mut sigterm) => {
                sigterm.recv().await;
            }
            Err(e) => {
                warn!(error = %e, "Failed to listen for SIGTERM");
                std::future::pending::<()>().await;
            }
        }
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        () = ctrl_c => info!("Received Ctrl+C, shutting down"),
        () = terminate => info!("Received SIGTERM, shutting down"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DEADLINE: Duration = Duration::from_secs(25);

    #[tokio::test(start_paused = true)]
    async fn work_that_finishes_returns_its_output() {
        let shutdown = CancellationToken::new();

        let output = finish_within(async { 7 }, &shutdown, DEADLINE).await;

        assert_eq!(output, Some(7));
    }

    #[tokio::test(start_paused = true)]
    async fn work_still_running_at_the_deadline_is_abandoned() {
        let shutdown = CancellationToken::new();
        shutdown.cancel();

        let output = finish_within(std::future::pending::<()>(), &shutdown, DEADLINE).await;

        assert_eq!(output, None);
    }

    #[tokio::test(start_paused = true)]
    async fn the_deadline_counts_from_cancellation() {
        let shutdown = CancellationToken::new();
        let cancel = shutdown.clone();

        // Cancelled after 90 seconds, the work finishes at 100: inside the
        // deadline, although it ran far longer than 25 seconds in total.
        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_secs(90)).await;
            cancel.cancel();
        });
        let work = async {
            tokio::time::sleep(Duration::from_secs(100)).await;
            "done"
        };

        assert_eq!(finish_within(work, &shutdown, DEADLINE).await, Some("done"));
    }
}
