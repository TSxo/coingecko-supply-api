use std::time::Duration;

use axum::Router;
use axum::extract::State;
use axum::http::header;
use axum::response::IntoResponse;
use axum::routing::get;
use metrics_exporter_prometheus::PrometheusHandle;
use tokio::net::TcpListener;
use tokio_util::sync::CancellationToken;
use tracing::info;

use super::config::AdminConfig;

/// How often histogram buckets are compacted. The exporter requires this to
/// run periodically when no HTTP listener of its own is used.
const UPKEEP_INTERVAL: Duration = Duration::from_secs(5);

/// The Prometheus text exposition format, version 0.0.4.
const PROMETHEUS_CONTENT_TYPE: &str = "text/plain; version=0.0.4; charset=utf-8";

/// Builds the admin router: `GET /metrics` renders every recorded metric.
pub fn router(handle: PrometheusHandle) -> Router {
    Router::new()
        .route("/metrics", get(metrics))
        .with_state(handle)
}

async fn metrics(State(handle): State<PrometheusHandle>) -> impl IntoResponse {
    (
        [(header::CONTENT_TYPE, PROMETHEUS_CONTENT_TYPE)],
        handle.render(),
    )
}

/// The admin listener: a bound socket, the router, and the metrics handle.
pub struct AdminServer {
    listener: TcpListener,
    handle: PrometheusHandle,
}

impl AdminServer {
    /// Binds the admin listener.
    ///
    /// # Errors
    ///
    /// Returns an I/O error if the address cannot be bound.
    pub async fn build(config: &AdminConfig, handle: PrometheusHandle) -> std::io::Result<Self> {
        let listener = TcpListener::bind((config.host.as_str(), config.port)).await?;

        Ok(Self { listener, handle })
    }

    /// Returns the bound port.
    ///
    /// # Errors
    ///
    /// Returns an I/O error if the local address cannot be read.
    pub fn port(&self) -> std::io::Result<u16> {
        Ok(self.listener.local_addr()?.port())
    }

    /// Serves `/metrics` and runs the exporter's upkeep until `shutdown` is
    /// cancelled.
    ///
    /// # Errors
    ///
    /// Returns an I/O error if the server fails.
    pub async fn run(self, shutdown: CancellationToken) -> std::io::Result<()> {
        info!(address = %self.listener.local_addr()?, "Admin server listening");

        let upkeep_handle = self.handle.clone();
        let upkeep_shutdown = shutdown.clone();
        let upkeep = tokio::spawn(async move {
            let mut ticker = tokio::time::interval(UPKEEP_INTERVAL);
            loop {
                tokio::select! {
                    () = upkeep_shutdown.cancelled() => break,
                    _ = ticker.tick() => upkeep_handle.run_upkeep(),
                }
            }
        });

        let served = axum::serve(self.listener, router(self.handle))
            .with_graceful_shutdown(shutdown.cancelled_owned())
            .await;

        upkeep.abort();
        info!("Admin server stopped");
        served
    }
}
