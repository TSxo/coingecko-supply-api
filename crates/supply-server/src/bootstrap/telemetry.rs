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

/// Runs the Prometheus exporter's upkeep in the background, until `shutdown`
/// is cancelled.
#[must_use]
pub fn spawn_metrics_upkeep(
    handle: PrometheusHandle,
    shutdown: CancellationToken,
) -> JoinHandle<()> {
    tokio::spawn(async move {
        let mut ticker = tokio::time::interval(UPKEEP_INTERVAL);
        loop {
            tokio::select! {
                () = shutdown.cancelled() => break,
                _ = ticker.tick() => handle.run_upkeep(),
            }
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test(start_paused = true)]
    async fn metrics_upkeep_runs_until_shutdown() {
        let handle = PrometheusBuilder::new().build_recorder().handle();
        let shutdown = CancellationToken::new();
        let upkeep = spawn_metrics_upkeep(handle, shutdown.clone());

        tokio::time::sleep(UPKEEP_INTERVAL * 3).await;
        assert!(!upkeep.is_finished());

        shutdown.cancel();
        upkeep.await.unwrap();
    }
}
