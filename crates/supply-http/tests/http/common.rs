//! Shared helpers for the HTTP tests.

#![expect(clippy::unused_async_trait_impl, reason = "mocks: nothing to await")]

use std::sync::{Arc, LazyLock};
use std::time::{Duration, SystemTime};

use alloy_primitives::U256;
use axum::Router;
use axum::body::Body;
use axum::http::{HeaderMap, Request, StatusCode};
use supply_core::domain::TokenSupply;
use supply_core::port::SupplyError;
use supply_core::port::inbound::QuerySupply;
use supply_http::{ServerConfig, router};
use tower::ServiceExt;

static TRACING: LazyLock<()> = LazyLock::new(|| {
    tracing_subscriber::fmt().with_writer(std::io::sink).init();
});

/// Sets up tracing once, writing to a sink, so the middleware's spans run.
pub fn init_tracing() {
    LazyLock::force(&TRACING);
}

/// Whole tokens, in base units, for an 18-decimal token.
#[must_use]
pub fn tokens(n: u64) -> U256 {
    U256::from(n) * U256::from(10u64).pow(U256::from(18u64))
}

/// A supply of 4,242 total and 4,200 circulating tokens, fetched now.
#[must_use]
pub fn fresh_supply() -> TokenSupply {
    supply_fetched_at(SystemTime::now())
}

/// The same supply, fetched two hours ago, as after hours of failed refreshes.
#[must_use]
pub fn stale_supply() -> TokenSupply {
    supply_fetched_at(SystemTime::now() - Duration::from_secs(7_200))
}

fn supply_fetched_at(at: SystemTime) -> TokenSupply {
    TokenSupply::new(tokens(4_242), tokens(4_200), 18, 1, at).unwrap()
}

/// The server settings every HTTP test uses.
#[must_use]
pub fn server_config() -> ServerConfig {
    ServerConfig {
        host: "127.0.0.1".into(),
        port: 0,
        request_timeout: 10,
        max_concurrent_requests: 256,
    }
}

/// The application router over a service whose current supply is `supply`.
pub fn router_serving(supply: TokenSupply) -> Router {
    stub_router(Ok(supply))
}

/// The application router over a service that fails every read with
/// `error()`.
pub fn router_failing(error: fn() -> SupplyError) -> Router {
    stub_router(Err(error))
}

/// A healthy service: a fresh supply.
pub fn ready() -> Router {
    router_serving(fresh_supply())
}

/// A service with no supply yet, as before the first refresh.
pub fn not_ready() -> Router {
    router_failing(|| SupplyError::NotReady)
}

fn stub_router(current: Result<TokenSupply, fn() -> SupplyError>) -> Router {
    init_tracing();
    router(Arc::new(StubService { current }), &server_config())
}

/// A [`QuerySupply`] with a fixed answer. The error is built on each call,
/// because `SupplyError` cannot be cloned.
struct StubService {
    current: Result<TokenSupply, fn() -> SupplyError>,
}

impl QuerySupply for StubService {
    async fn current(&self) -> Result<TokenSupply, SupplyError> {
        match &self.current {
            Ok(supply) => Ok(supply.clone()),
            Err(error) => Err(error()),
        }
    }
}

/// A response's status, headers, and body.
pub struct TestResponse {
    pub status: StatusCode,
    pub headers: HeaderMap,
    pub body: String,
}

impl TestResponse {
    #[must_use]
    pub fn json(&self) -> serde_json::Value {
        serde_json::from_str(&self.body).expect("body is not JSON")
    }
}

/// Sends one request through `router` in-process.
pub async fn send(router: Router, request: Request<Body>) -> TestResponse {
    let response = router.oneshot(request).await.expect("router is infallible");

    let status = response.status();
    let headers = response.headers().clone();
    let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap();

    TestResponse {
        status,
        headers,
        body: String::from_utf8(bytes.to_vec()).unwrap(),
    }
}

/// Sends `GET path` through `router` in-process.
pub async fn get(router: Router, path: &str) -> TestResponse {
    send(router, Request::get(path).body(Body::empty()).unwrap()).await
}
