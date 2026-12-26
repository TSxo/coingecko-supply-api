use std::sync::Arc;
use std::time::Duration;

use alloy::providers::{Provider, ProviderBuilder};
use alloy::rpc::client::ClientBuilder;
use alloy::transports::layers::RetryBackoffLayer;
use supply_core::port::SupplyError;

use super::config::BlockchainConfig;
use super::error::ConnectError;
use super::retry::TransientRetryPolicy;

/// A connection to one EVM chain, shared by the blockchain adapters.
///
/// It pairs the alloy provider with the time limit on each read, so every
/// adapter built from it applies the same limit.
pub struct BlockchainClient<P> {
    provider: Arc<P>,
    timeout: Duration,
}

// Implemented by hand: deriving `Clone` would require `P: Clone`, but only the
// `Arc` is cloned.
impl<P> Clone for BlockchainClient<P> {
    fn clone(&self) -> Self {
        Self {
            provider: Arc::clone(&self.provider),
            timeout: self.timeout,
        }
    }
}

impl<P: Provider> BlockchainClient<P> {
    /// Wraps `provider`, failing any read that takes longer than `timeout`.
    ///
    /// [`connect`] builds one from the configuration; tests use this to wrap a
    /// mocked or Anvil provider.
    pub const fn new(provider: Arc<P>, timeout: Duration) -> Self {
        Self { provider, timeout }
    }

    /// The alloy provider that RPC calls go through.
    pub(super) fn provider(&self) -> &P {
        &self.provider
    }

    /// Runs `read`, failing with [`SupplyError::Upstream`] if it takes longer
    /// than the client's timeout.
    ///
    /// The limit covers every RPC call and retry inside `read`, so one hung
    /// node cannot stall a refresh past the next tick.
    pub(super) async fn within<T, F>(&self, read: F) -> Result<T, SupplyError>
    where
        F: Future<Output = Result<T, SupplyError>>,
    {
        within(self.timeout, read).await
    }
}

/// Connects to the RPC in `config` and checks that it is on the configured
/// chain.
///
/// Rate-limited and transient RPC errors, such as a `502` or a dropped
/// connection, are retried with exponential backoff, within the read timeout.
/// The chain check matters because a wrong RPC URL would otherwise report
/// another chain's supply.
///
/// # Errors
///
/// Returns a [`ConnectError`] if the RPC URL is invalid, the chain ID cannot be
/// read, or the RPC is on a different chain.
pub async fn connect(
    config: &BlockchainConfig,
) -> Result<BlockchainClient<impl Provider + 'static>, ConnectError> {
    let url = config
        .rpc_url
        .parse()
        .map_err(|e| ConnectError::InvalidUrl(Box::new(e)))?;

    let retry = RetryBackoffLayer::new_with_policy(
        config.max_retries,
        config.initial_backoff_ms,
        config.compute_units_per_second,
        TransientRetryPolicy {
            initial_backoff: Duration::from_millis(config.initial_backoff_ms),
        },
    );

    let rpc = ClientBuilder::default().layer(retry).http(url);
    let client = BlockchainClient::new(
        Arc::new(ProviderBuilder::new().connect_client(rpc)),
        Duration::from_secs(config.rpc_timeout),
    );

    let chain_id = client
        .within(async {
            client
                .provider()
                .get_chain_id()
                .await
                .map_err(SupplyError::upstream)
        })
        .await
        .map_err(ConnectError::ChainId)?;

    if chain_id != config.chain_id {
        return Err(ConnectError::WrongChain {
            expected: config.chain_id,
            actual: chain_id,
        });
    }

    Ok(client)
}

async fn within<T, F>(timeout: Duration, read: F) -> Result<T, SupplyError>
where
    F: Future<Output = Result<T, SupplyError>>,
{
    match tokio::time::timeout(timeout, read).await {
        Ok(result) => result,
        Err(elapsed) => Err(SupplyError::upstream(elapsed)),
    }
}

#[cfg(test)]
mod tests {
    use std::io::{Read, Write};
    use std::net::TcpListener;

    use alloy::transports::mock::Asserter;

    use super::*;

    const BAD_GATEWAY: &str =
        "HTTP/1.1 502 Bad Gateway\r\ncontent-length: 0\r\nconnection: close\r\n\r\n";
    const CHAIN_ID_ONE: &str = "HTTP/1.1 200 OK\r\ncontent-length: 39\r\nconnection: close\r\n\r\n\
        {\"jsonrpc\":\"2.0\",\"id\":0,\"result\":\"0x1\"}";
    const HANG_UP: &str = "";

    /// Starts an RPC that answers one request with each of `replies`, in order,
    /// and returns the settings to connect to it.
    fn rpc_replying(replies: &'static [&'static str]) -> BlockchainConfig {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let rpc_url = format!("http://{}", listener.local_addr().unwrap());

        std::thread::spawn(move || {
            for reply in replies {
                let (mut stream, _) = listener.accept().unwrap();

                // Read the whole JSON request, so closing does not reset it.
                let mut request = Vec::new();
                while !request.ends_with(b"}") {
                    let mut chunk = [0; 1024];
                    let read = stream.read(&mut chunk).unwrap();
                    assert!(read > 0, "the request ended early");
                    request.extend_from_slice(&chunk[..read]);
                }

                stream.write_all(reply.as_bytes()).unwrap();
            }
        });

        BlockchainConfig {
            rpc_url,
            chain_id: 1,
            rpc_timeout: 30,
            max_retries: 2,
            initial_backoff_ms: 1,
            compute_units_per_second: 330,
        }
    }

    #[tokio::test]
    async fn transient_rpc_failures_are_retried() {
        let config = rpc_replying(&[BAD_GATEWAY, HANG_UP, CHAIN_ID_ONE]);

        if let Err(error) = connect(&config).await {
            panic!("both failures should be retried: {error:?}");
        }
    }

    #[tokio::test]
    async fn an_rpc_on_another_chain_is_rejected() {
        let config = BlockchainConfig {
            chain_id: 2,
            ..rpc_replying(&[CHAIN_ID_ONE])
        };

        let Err(error) = connect(&config).await else {
            panic!("the wrong chain should not connect");
        };

        assert!(
            matches!(
                error,
                ConnectError::WrongChain {
                    expected: 2,
                    actual: 1
                }
            ),
            "{error:?}"
        );
    }

    #[tokio::test(start_paused = true)]
    async fn the_client_applies_its_own_timeout() {
        let provider = ProviderBuilder::new().connect_mocked_client(Asserter::new());
        let client = BlockchainClient::new(Arc::new(provider), Duration::from_secs(5));
        let never = std::future::pending::<Result<(), SupplyError>>();

        // The outer limit turns a client that never gives up into a failure
        // rather than a hang.
        let result = tokio::time::timeout(Duration::from_secs(6), client.within(never))
            .await
            .expect("the client should give up after 5 seconds");

        assert!(matches!(result, Err(SupplyError::Upstream(_))));
    }

    #[tokio::test]
    async fn an_invalid_rpc_url_fails_without_revealing_it() {
        let config = BlockchainConfig {
            // No scheme, so it never parses, and the test never dials out.
            rpc_url: "rpc.example/v1/secret-key".into(),
            chain_id: 1,
            rpc_timeout: 30,
            max_retries: 0,
            initial_backoff_ms: 500,
            compute_units_per_second: 330,
        };

        let Err(error) = connect(&config).await else {
            panic!("an invalid URL should not connect");
        };

        assert!(matches!(error, ConnectError::InvalidUrl(_)), "{error}");
        assert!(!error.to_string().contains("secret-key"), "{error}");
    }

    #[tokio::test(start_paused = true)]
    async fn a_read_that_takes_too_long_is_an_upstream_error() {
        let never = std::future::pending::<Result<(), SupplyError>>();

        let result = within(Duration::from_secs(30), never).await;

        assert!(matches!(result, Err(SupplyError::Upstream(_))));
    }

    #[tokio::test]
    async fn a_read_within_the_limit_returns_its_result() {
        let result = within(Duration::from_secs(30), async { Ok::<_, SupplyError>(7) }).await;

        assert_eq!(result.unwrap(), 7);
    }
}
