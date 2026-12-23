//! The server over a real TCP socket, including graceful shutdown.
//!
//! The rest of the HTTP tests drive the router in-process, in `supply-http`.
//! These bind a real port, because binding and shutdown belong to the binary.

use std::sync::{Arc, LazyLock};
use std::time::Duration;

use alloy_primitives::{Address, U256, address};
use supply_core::domain::{ExcludedSources, Source, SupplySnapshot, Token};
use supply_core::port::SupplyError;
use supply_core::port::inbound::RefreshSupply;
use supply_core::port::outbound::TokenSupplyProvider;
use supply_core::service::TokenSupplyTracker;
use supply_http::ServerConfig;
use supply_server::adapter::inbound::listener::Listener;
use supply_server::adapter::outbound::persistence::InMemoryTokenSupplyRepository;
use supply_server::bootstrap::telemetry::setup_tracing;
use tokio::task::JoinHandle;
use tokio_util::sync::CancellationToken;

static TRACING: LazyLock<()> = LazyLock::new(|| {
    setup_tracing(std::io::sink);
});

/// Whole tokens, in base units, for an 18-decimal token.
fn tokens(n: u64) -> U256 {
    U256::from(n) * U256::from(10u64).pow(U256::from(18u64))
}

/// The server settings for these tests, on a free port.
fn server_config() -> ServerConfig {
    ServerConfig {
        host: "127.0.0.1".into(),
        port: 0,
        request_timeout: 10,
        max_concurrent_requests: 256,
    }
}

/// Reports a total supply of 4,242 tokens, with 42 held by the first excluded
/// source and none by the others.
struct MockSupply;

#[expect(clippy::unused_async_trait_impl, reason = "a mock: nothing to await")]
impl TokenSupplyProvider for MockSupply {
    async fn fetch_snapshot(
        &self,
        _token: &Token,
        holders: &[Address],
    ) -> Result<SupplySnapshot, SupplyError> {
        let balances = holders
            .iter()
            .enumerate()
            .map(|(i, h)| (*h, if i == 0 { tokens(42) } else { U256::ZERO }))
            .collect();

        Ok(SupplySnapshot {
            block_number: 1,
            total_supply: tokens(4_242),
            balances,
        })
    }
}

/// The real server on a free port, backed by the real core service after one
/// refresh.
struct TestServer {
    address: String,
    shutdown: CancellationToken,
    task: JoinHandle<std::io::Result<()>>,
}

impl TestServer {
    async fn start() -> Self {
        LazyLock::force(&TRACING);

        let token = Token::new(
            "Supply",
            "SUPPLY",
            address!("0xe7f1725E7734CE288F8367e1Bb143E90bb3F0512"),
            18,
        )
        .unwrap();
        let sink = address!("0x5FbDB2315678afecb367f032d93F642f64180aa3");
        let sources = ExcludedSources::new(vec![Source::new("Sink", sink)]).unwrap();

        let service = Arc::new(TokenSupplyTracker::new(
            MockSupply,
            InMemoryTokenSupplyRepository::new(),
            token,
            sources,
        ));
        service.refresh().await.unwrap();

        let config = server_config();
        let listener = Listener::bind("http", &config.host, config.port)
            .await
            .unwrap();
        let address = format!("http://127.0.0.1:{}", listener.port().unwrap());
        let shutdown = CancellationToken::new();
        let router = supply_http::router(service, &config);
        let task = tokio::spawn(listener.serve(router, shutdown.clone()));

        Self {
            address,
            shutdown,
            task,
        }
    }

    fn url(&self, path: &str) -> String {
        format!("{}{path}", self.address)
    }

    async fn get_json(&self, path: &str) -> serde_json::Value {
        reqwest::get(self.url(path))
            .await
            .unwrap()
            .json()
            .await
            .unwrap()
    }

    /// Cancels the shutdown token and waits, at most five seconds, for the
    /// server to stop.
    async fn stop(self) -> std::io::Result<()> {
        self.shutdown.cancel();

        tokio::time::timeout(Duration::from_secs(5), self.task)
            .await
            .expect("server should stop within 5 seconds")
            .unwrap()
    }
}

#[tokio::test]
async fn serves_the_supply_derived_by_the_core_over_tcp() {
    let server = TestServer::start().await;

    let total = server.get_json("/v1/total").await;
    let circulating = server.get_json("/v1/circulating").await;

    assert_eq!(total["result"], "4242.000000000000000000");
    // 4,242 total less the 42 held by the excluded source.
    assert_eq!(circulating["result"], "4200.000000000000000000");

    server.stop().await.unwrap();
}

#[tokio::test]
async fn stops_cleanly_when_shutdown_is_cancelled() {
    let server = TestServer::start().await;
    let livez = server.url("/livez");

    assert!(reqwest::get(&livez).await.unwrap().status().is_success());

    server
        .stop()
        .await
        .expect("server should stop without an error");

    assert!(
        reqwest::get(&livez).await.is_err(),
        "the listener should be closed"
    );
}
