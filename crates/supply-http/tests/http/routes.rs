//! The supply and probe routes, driven in-process.

use axum::http::{StatusCode, header};
use supply_core::domain::InvalidData;
use supply_core::port::SupplyError;

use crate::common::{get, not_ready, ready, router_failing, router_serving, stale_supply};

#[tokio::test]
async fn total_supply_returns_the_formatted_total() {
    let response = get(ready(), "/v1/total").await;

    assert_eq!(response.status, StatusCode::OK);
    assert_eq!(response.json()["result"], "4242.000000000000000000");
}

#[tokio::test]
async fn circulating_supply_returns_the_formatted_circulating_supply() {
    let response = get(ready(), "/v1/circulating").await;

    assert_eq!(response.status, StatusCode::OK);
    assert_eq!(response.json()["result"], "4200.000000000000000000");
}

#[tokio::test]
async fn supply_endpoints_serve_stale_data() {
    // The last good value is still served; staleness is for alerting.
    for path in ["/v1/total", "/v1/circulating"] {
        let response = get(router_serving(stale_supply()), path).await;

        assert_eq!(response.status, StatusCode::OK, "{path}");
    }
}

#[tokio::test]
async fn supply_endpoints_are_unavailable_before_the_first_refresh() {
    for path in ["/v1/total", "/v1/circulating"] {
        let response = get(not_ready(), path).await;

        assert_eq!(response.status, StatusCode::SERVICE_UNAVAILABLE, "{path}");
        assert_eq!(
            response.json()["error"],
            "token supply is not available yet"
        );
    }
}

#[tokio::test]
async fn invalid_data_is_a_500_without_internal_details() {
    let router = router_failing(|| InvalidData::ExcludedOverflow.into());

    let response = get(router, "/v1/total").await;

    assert_eq!(response.status, StatusCode::INTERNAL_SERVER_ERROR);
    assert_eq!(response.json()["error"], "internal server error");
    assert!(!response.body.contains("excluded"));
}

#[tokio::test]
async fn unknown_routes_are_404() {
    let response = get(ready(), "/v1/unknown").await;

    assert_eq!(response.status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn livez_is_ok_even_without_data() {
    let response = get(not_ready(), "/livez").await;

    assert_eq!(response.status, StatusCode::OK);
}

#[tokio::test]
async fn readyz_is_ready_once_any_supply_is_recorded() {
    // A stale supply is still ready: failing it would take every instance out
    // of rotation at once, while the supply endpoints still serve.
    let cases = [
        ("fresh", ready(), StatusCode::OK),
        ("stale", router_serving(stale_supply()), StatusCode::OK),
        ("not ready", not_ready(), StatusCode::SERVICE_UNAVAILABLE),
        (
            "storage error",
            router_failing(|| SupplyError::storage(std::io::Error::other("down"))),
            StatusCode::SERVICE_UNAVAILABLE,
        ),
    ];

    for (name, router, expected) in cases {
        let response = get(router, "/readyz").await;

        assert_eq!(response.status, expected, "{name}");
        assert!(response.body.is_empty(), "{name}: body should be empty");
    }
}

#[tokio::test]
async fn successful_supply_responses_are_cacheable_for_a_minute() {
    let response = get(ready(), "/v1/total").await;

    assert_eq!(
        response.headers[header::CACHE_CONTROL],
        "public, max-age=60"
    );
}

#[tokio::test]
async fn error_responses_are_not_cacheable() {
    let response = get(not_ready(), "/v1/total").await;

    assert_eq!(response.status, StatusCode::SERVICE_UNAVAILABLE);
    assert!(!response.headers.contains_key(header::CACHE_CONTROL));
}
