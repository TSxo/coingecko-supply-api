//! Logging and metrics setup.
//!
//! Logs are JSON, one object per event, at the level in `RUST_LOG`. Metrics go
//! to a Prometheus recorder whose handle the admin listener renders at
//! `/metrics`, with the histogram buckets each adapter declares.

use std::time::Duration;

use metrics_exporter_prometheus::{BuildError, Matcher, PrometheusBuilder, PrometheusHandle};
use tokio::task::JoinHandle;
use tokio_util::sync::CancellationToken;
use tracing_subscriber::EnvFilter;
use tracing_subscriber::fmt::MakeWriter;

/// How often histogram buckets are compacted. The exporter requires this to
/// run periodically when no HTTP listener of its own is used.
const UPKEEP_INTERVAL: Duration = Duration::from_secs(5);

/// Sets up structured logging: one JSON object per event, written to `sink`.
///
/// Each event carries `timestamp`, `level` (such as `"INFO"`), `target`, its
/// fields, and the fields of the span it was logged in, so a request's log
/// line includes its method, route, request ID, status, and latency. The level
/// comes from `RUST_LOG`, and defaults to `info`.
pub fn setup_tracing<Sink>(sink: Sink)
where
    Sink: for<'a> MakeWriter<'a> + Send + Sync + 'static,
{
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));

    tracing_subscriber::fmt()
        .json()
        .flatten_event(true)
        .with_current_span(true)
        .with_span_list(false)
        .with_env_filter(filter)
        .with_writer(sink)
        .init();
}

/// Installs the global Prometheus recorder and returns its handle, which the
/// admin listener renders at `/metrics`.
///
/// Each `(name, buckets)` pair in `histograms` gets explicit bucket bounds, so
/// Prometheus can compute quantiles such as p95 with `histogram_quantile`.
/// The adapter that records a histogram declares its buckets.
///
/// # Errors
///
/// Returns an error if a recorder is already installed or a bucket list is
/// empty.
pub fn install_metrics(histograms: &[(&str, &[f64])]) -> Result<PrometheusHandle, BuildError> {
    let mut builder = PrometheusBuilder::new();

    for &(name, buckets) in histograms {
        builder = builder.set_buckets_for_metric(Matcher::Full(name.into()), buckets)?;
    }

    builder.install_recorder()
}

/// Calls `upkeep`, the Prometheus exporter's, in the background every five
/// seconds, until `shutdown` is cancelled.
///
/// It takes a function because the exporter's upkeep only frees memory, which a
/// test cannot see.
#[must_use]
pub fn spawn_metrics_upkeep(
    upkeep: impl Fn() + Send + 'static,
    shutdown: CancellationToken,
) -> JoinHandle<()> {
    tokio::spawn(async move {
        let mut ticker = tokio::time::interval(UPKEEP_INTERVAL);
        loop {
            tokio::select! {
                () = shutdown.cancelled() => break,
                _ = ticker.tick() => upkeep(),
            }
        }
    })
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicU32, Ordering};

    use super::*;

    #[tokio::test(start_paused = true)]
    async fn metrics_upkeep_runs_until_shutdown() {
        let calls = Arc::new(AtomicU32::new(0));
        let counter = Arc::clone(&calls);
        let shutdown = CancellationToken::new();
        let upkeep = spawn_metrics_upkeep(
            move || {
                counter.fetch_add(1, Ordering::SeqCst);
            },
            shutdown.clone(),
        );

        // Half an interval past the third, so no tick is due at the check.
        tokio::time::sleep(UPKEEP_INTERVAL * 7 / 2).await;
        assert_eq!(
            calls.load(Ordering::SeqCst),
            4,
            "at once, then each interval"
        );
        assert!(!upkeep.is_finished());

        shutdown.cancel();
        upkeep.await.unwrap();
    }
}
