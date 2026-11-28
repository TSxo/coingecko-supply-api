//! The request metrics, served only on the admin listener's `/metrics`.

use std::sync::LazyLock;

use axum::http::{StatusCode, header};
use coingecko_supply::adapter::inbound::admin;
use coingecko_supply::adapter::inbound::http::{
    HTTP_REQUEST_DURATION_BUCKETS, HTTP_REQUEST_DURATION_SECONDS,
};
use coingecko_supply::bootstrap::telemetry::install_metrics;
use metrics_exporter_prometheus::PrometheusHandle;

use crate::common::{get, ready};

/// The process-wide recorder, installed once for this test binary.
static METRICS: LazyLock<PrometheusHandle> = LazyLock::new(|| {
    install_metrics(&[(HTTP_REQUEST_DURATION_SECONDS, HTTP_REQUEST_DURATION_BUCKETS)])
        .expect("Failed to install the recorder")
});

/// Fails, showing the whole output, unless `output` contains `expected`.
#[track_caller]
fn assert_contains(output: &str, expected: &str) {
    assert!(
        output.contains(expected),
        "missing {expected} in:\n{output}"
    );
}

#[tokio::test]
async fn requests_are_counted_by_method_route_and_status() {
    let handle = METRICS.clone();

    get(ready(), "/v1/circulating").await;
    get(ready(), "/no/such/route/12345").await;

    let output = handle.render();

    assert_contains(
        &output,
        r#"http_requests_total{method="GET",route="/v1/circulating",status="200"}"#,
    );

    // Unmatched paths share one label value, so cardinality stays bounded.
    assert_contains(
        &output,
        r#"http_requests_total{method="GET",route="unmatched",status="404"}"#,
    );

    assert!(!output.contains("12345"), "{output}");

    // Latency is a histogram with explicit buckets.
    assert_contains(
        &output,
        r#"http_request_duration_seconds_bucket{method="GET",route="/v1/circulating",status="200",le="0.005"}"#,
    );
}

#[tokio::test]
async fn the_admin_router_serves_metrics_in_prometheus_format() {
    let handle = METRICS.clone();
    get(ready(), "/livez").await;

    let response = get(admin::router(handle), "/metrics").await;

    assert_eq!(response.status, StatusCode::OK);
    assert!(
        response.headers[header::CONTENT_TYPE]
            .to_str()
            .unwrap()
            .starts_with("text/plain; version=0.0.4")
    );
    assert_contains(&response.body, r#"route="/livez""#);
}

#[tokio::test]
async fn metrics_are_not_served_on_the_public_router() {
    let response = get(ready(), "/metrics").await;

    assert_eq!(response.status, StatusCode::NOT_FOUND);
}
