use alloy::eips::BlockId;
use alloy::primitives::Address;
use alloy::providers::Provider;
use futures_util::future::try_join_all;
use supply_core::domain::{SupplySnapshot, Token};
use supply_core::port::SupplyError;
use supply_core::port::outbound::TokenSupplyProvider;
use tracing::info;

use super::client::BlockchainClient;
use super::contracts::IERC20;

/// Reads token supply data from an EVM chain through the ERC-20 interface.
///
/// Implements [`TokenSupplyProvider`]. Every value in a snapshot is read at the
/// same block, so a transfer, mint, or burn between calls cannot make the total
/// and the balances disagree.
pub struct BlockchainTokenSupplyProvider<P: Provider> {
    client: BlockchainClient<P>,
}

impl<P: Provider> BlockchainTokenSupplyProvider<P> {
    /// Creates a provider that reads through `client`, which bounds each
    /// whole snapshot read, retries included.
    #[must_use]
    pub const fn new(client: BlockchainClient<P>) -> Self {
        Self { client }
    }

    /// Reads the total supply and every balance at the latest block.
    ///
    /// The block is fixed first, then every read runs concurrently against it.
    async fn read_snapshot(
        &self,
        token: &Token,
        holders: &[Address],
    ) -> Result<SupplySnapshot, SupplyError> {
        let block_number = self
            .client
            .provider()
            .get_block_number()
            .await
            .map_err(SupplyError::upstream)?;
        let block = BlockId::number(block_number);

        info!(%token, block = block_number, "Reading token supply");

        let contract = IERC20::new(token.address(), self.client.provider());

        let total_supply = async {
            contract
                .totalSupply()
                .block(block)
                .call()
                .await
                .map_err(SupplyError::upstream)
        };

        let balances = try_join_all(holders.iter().map(|&holder| {
            let contract = &contract;
            async move {
                let balance = contract
                    .balanceOf(holder)
                    .block(block)
                    .call()
                    .await
                    .map_err(SupplyError::upstream)?;

                Ok((holder, balance))
            }
        }));

        let (total_supply, balances) = tokio::try_join!(total_supply, balances)?;

        Ok(SupplySnapshot {
            block_number,
            total_supply,
            balances,
        })
    }
}

impl<P: Provider> TokenSupplyProvider for BlockchainTokenSupplyProvider<P> {
    async fn fetch_snapshot(
        &self,
        token: &Token,
        holders: &[Address],
    ) -> Result<SupplySnapshot, SupplyError> {
        self.client.within(self.read_snapshot(token, holders)).await
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::time::Duration;

    use alloy::primitives::{Bytes, U64, U256, address};
    use alloy::providers::ProviderBuilder;
    use alloy::sol_types::SolValue;
    use alloy::transports::mock::Asserter;

    use super::*;

    const SINK: Address = address!("0x00000000000000000000000000000000000000aa");
    const TREASURY: Address = address!("0x00000000000000000000000000000000000000bb");

    fn token() -> Token {
        Token::new(
            "Supply",
            "SUPPLY",
            address!("0xe7f1725E7734CE288F8367e1Bb143E90bb3F0512"),
            18,
        )
        .unwrap()
    }

    /// An ABI-encoded `uint256`, as an `eth_call` returns it.
    fn encoded(value: u64) -> Bytes {
        Bytes::from(U256::from(value).abi_encode())
    }

    /// A provider whose RPC responses come from `asserter`, in order.
    fn mocked(asserter: &Asserter) -> BlockchainTokenSupplyProvider<impl Provider> {
        let provider = ProviderBuilder::new().connect_mocked_client(asserter.clone());
        let client = BlockchainClient::new(Arc::new(provider), Duration::from_secs(5));

        BlockchainTokenSupplyProvider::new(client)
    }

    #[tokio::test]
    async fn reads_the_total_and_each_balance_at_the_latest_block() {
        let asserter = Asserter::new();
        asserter.push_success(&U64::from(100)); // eth_blockNumber
        asserter.push_success(&encoded(1_000)); // totalSupply()
        asserter.push_success(&encoded(100)); // balanceOf(SINK)
        asserter.push_success(&encoded(250)); // balanceOf(TREASURY)

        let snapshot = mocked(&asserter)
            .fetch_snapshot(&token(), &[SINK, TREASURY])
            .await
            .unwrap();

        assert_eq!(snapshot.block_number, 100);
        assert_eq!(snapshot.total_supply, U256::from(1_000));
        assert_eq!(
            snapshot.balances,
            vec![(SINK, U256::from(100)), (TREASURY, U256::from(250))]
        );
        assert!(asserter.read_q().is_empty(), "every response was used");
    }

    #[tokio::test]
    async fn an_rpc_error_is_an_upstream_error() {
        let asserter = Asserter::new();
        asserter.push_success(&U64::from(100));
        asserter.push_failure_msg("execution reverted");

        let result = mocked(&asserter).fetch_snapshot(&token(), &[SINK]).await;

        assert!(matches!(result, Err(SupplyError::Upstream(_))));
    }
}
