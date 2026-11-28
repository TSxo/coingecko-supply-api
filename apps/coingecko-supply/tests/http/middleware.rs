//! The middleware stack: request IDs, panics, timeouts, and load shedding.

use std::time::Duration;

use axum::Router;
use axum::body::Body;
use axum::http::{Request, StatusCode};
use axum::routing::{MethodRouter, get as get_route};
use coingecko_supply::adapter::inbound::http::middleware::{Limits, REQUEST_ID_HEADER, apply};

use crate::common::{get, init_tracing, ready, send};

/// The middleware stack around a single route at `path`, with the given
/// request timeout and concurrency limit.
fn with_middleware(
    path: &str,
    route: MethodRouter,
    request_timeout: Duration,
    max_concurrent_requests: usize,
) -> Router {
    init_tracing();
    apply(
        Router::new().route(path, route),
        Limits {
            request_timeout,
            max_concurrent_requests,
        },
    )
}

#[tokio::test]
async fn sets_a_request_id_when_none_is_sent() {
    let response = get(ready(), "/v1/total").await;

    let id = response
        .headers
        .get(&REQUEST_ID_HEADER)
        .expect("response should carry a request ID")
        .to_str()
        .unwrap();

    // A UUID: 36 characters, with hyphens.
    assert_eq!(id.len(), 36, "{id}");
}

#[tokio::test]
async fn propagates_the_callers_request_id() {
    let request = Request::get("/v1/total")
        .header(&REQUEST_ID_HEADER, "caller-supplied-id")
        .body(Body::empty())
        .unwrap();

    let response = send(ready(), request).await;

    assert_eq!(
        response.headers.get(&REQUEST_ID_HEADER).unwrap(),
        "caller-supplied-id"
    );
}

#[tokio::test]
async fn error_responses_carry_a_request_id_too() {
    let response = get(ready(), "/v1/unknown").await;

    assert_eq!(response.status, StatusCode::NOT_FOUND);
    assert!(response.headers.contains_key(&REQUEST_ID_HEADER));
}

#[tokio::test]
async fn a_panicking_handler_becomes_a_json_500() {
    let router = with_middleware(
        "/panic",
        get_route(|| async { panic!("boom") }),
        Duration::from_secs(10),
        256,
    );

    let response = get(router, "/panic").await;

    assert_eq!(response.status, StatusCode::INTERNAL_SERVER_ERROR);
    assert_eq!(response.json()["error"], "internal server error");
    assert!(response.headers.contains_key(&REQUEST_ID_HEADER));
}

#[tokio::test(start_paused = true)]
async fn a_slow_handler_times_out_with_503() {
    let router = with_middleware(
        "/slow",
        get_route(|| async {
            tokio::time::sleep(Duration::from_secs(60)).await;
            "too late"
        }),
        Duration::from_secs(1),
        256,
    );

    let response = get(router, "/slow").await;

    assert_eq!(response.status, StatusCode::SERVICE_UNAVAILABLE);
}

#[tokio::test(start_paused = true)]
async fn requests_beyond_the_concurrency_limit_are_shed_with_503() {
    let router = with_middleware(
        "/slow",
        get_route(|| async {
            tokio::time::sleep(Duration::from_secs(5)).await;
            "done"
        }),
        Duration::from_secs(10),
        1,
    );

    // The first request holds the only slot while it sleeps.
    let first = tokio::spawn(get(router.clone(), "/slow"));
    for _ in 0..10 {
        tokio::task::yield_now().await;
    }

    let second = get(router, "/slow").await;

    assert_eq!(second.status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(
        second.json()["error"],
        "the server is busy, try again shortly"
    );
    assert_eq!(first.await.unwrap().status, StatusCode::OK);
}
