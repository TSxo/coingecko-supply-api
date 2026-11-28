use std::sync::Arc;
use std::time::Duration;

use alloy::providers::{Provider, ProviderBuilder};
use alloy::rpc::client::ClientBuilder;
use alloy::transports::layers::RetryBackoffLayer;
use supply_core::domain::SupplyError;

use super::config::BlockchainConfig;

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
/// Rate-limited and transient RPC errors are retried with exponential backoff,
/// within the read timeout. The chain check matters because a wrong RPC URL
/// would otherwise report another chain's supply.
///
/// # Errors
///
/// Returns [`SupplyError::InvalidData`] if the RPC URL is invalid or the RPC is
/// on a different chain, or [`SupplyError::Upstream`] if the chain ID cannot be
/// read.
pub async fn connect(
    config: &BlockchainConfig,
) -> Result<BlockchainClient<impl Provider + 'static>, SupplyError> {
    let url = config
        .rpc_url
        .parse()
        .map_err(|e| SupplyError::InvalidData(format!("invalid blockchain.rpc_url: {e}")))?;

    let retry = RetryBackoffLayer::new(
        config.max_retries,
        config.initial_backoff_ms,
        config.compute_units_per_second,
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
        .await?;

    if chain_id != config.chain_id {
        return Err(SupplyError::InvalidData(format!(
            "the RPC is on chain {chain_id}, but blockchain.chain_id is {}",
            config.chain_id
        )));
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
    use super::*;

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
