//! The request metrics, and that the public router does not serve them.

use std::sync::LazyLock;

use axum::body::Body;
use axum::http::{Request, StatusCode};
use metrics_exporter_prometheus::{Matcher, PrometheusBuilder, PrometheusHandle};
use supply_http::{HTTP_REQUEST_DURATION_BUCKETS, HTTP_REQUEST_DURATION_SECONDS};

use crate::common::{get, ready, send};

/// The process-wide recorder, installed once for this test binary, with the
/// latency buckets the binary also uses.
static METRICS: LazyLock<PrometheusHandle> = LazyLock::new(|| {
    PrometheusBuilder::new()
        .set_buckets_for_metric(
            Matcher::Full(HTTP_REQUEST_DURATION_SECONDS.into()),
            HTTP_REQUEST_DURATION_BUCKETS,
        )
        .and_then(PrometheusBuilder::install_recorder)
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
async fn made_up_methods_share_one_label_value() {
    let handle = METRICS.clone();

    for method in ["MADEUP1", "MADEUP2"] {
        let request = Request::builder()
            .method(method)
            .uri("/livez")
            .body(Body::empty())
            .unwrap();

        let response = send(ready(), request).await;
        assert_eq!(response.status, StatusCode::METHOD_NOT_ALLOWED);
    }

    let output = handle.render();

    assert_contains(
        &output,
        r#"http_requests_total{method="other",route="/livez",status="405"} 2"#,
    );
    assert!(!output.contains("MADEUP"), "{output}");
}

#[tokio::test]
async fn metrics_are_not_served_on_the_public_router() {
    let response = get(ready(), "/metrics").await;

    assert_eq!(response.status, StatusCode::NOT_FOUND);
}
