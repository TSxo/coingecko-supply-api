//! Logging and metrics setup.
//!
//! Logs are JSON, one object per event, at the level in `RUST_LOG`. Metrics go
//! to a Prometheus recorder whose handle the admin listener renders at
//! `/metrics`, with the histogram buckets each adapter declares.

use metrics_exporter_prometheus::{BuildError, Matcher, PrometheusBuilder, PrometheusHandle};
use tracing_subscriber::EnvFilter;
use tracing_subscriber::fmt::MakeWriter;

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
