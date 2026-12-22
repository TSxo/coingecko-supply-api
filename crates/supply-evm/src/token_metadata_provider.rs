use alloy::primitives::Address;
use alloy::providers::Provider;
use supply_core::domain::Token;
use supply_core::port::SupplyError;
use supply_core::port::outbound::TokenMetadataProvider;
use tracing::info;

use super::client::BlockchainClient;
use super::contracts::IERC20;

/// Reads ERC-20 token metadata (name, symbol, and decimals) from an EVM chain.
///
/// Implements [`TokenMetadataProvider`].
pub struct BlockchainTokenMetadataProvider<P: Provider> {
    client: BlockchainClient<P>,
}

impl<P: Provider> BlockchainTokenMetadataProvider<P> {
    /// Creates a provider that reads through `client`, which bounds each
    /// metadata read.
    #[must_use]
    pub const fn new(client: BlockchainClient<P>) -> Self {
        Self { client }
    }

    /// Reads the name, symbol, and decimals concurrently.
    async fn read_metadata(&self, token_address: Address) -> Result<Token, SupplyError> {
        let contract = IERC20::new(token_address, self.client.provider());

        let name = contract.name();
        let symbol = contract.symbol();
        let decimals = contract.decimals();

        let (name, symbol, decimals) = tokio::join!(name.call(), symbol.call(), decimals.call());

        let token = Token::new(
            name.map_err(SupplyError::upstream)?,
            symbol.map_err(SupplyError::upstream)?,
            token_address,
            decimals.map_err(SupplyError::upstream)?,
        )?;

        Ok(token)
    }
}

impl<P: Provider> TokenMetadataProvider for BlockchainTokenMetadataProvider<P> {
    async fn fetch_token_metadata(&self, token_address: Address) -> Result<Token, SupplyError> {
        info!(token = %token_address, "Fetching token metadata");

        let token = self
            .client
            .within(self.read_metadata(token_address))
            .await?;

        info!(%token, "Token metadata retrieved");
        Ok(token)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::time::Duration;

    use alloy::primitives::{Bytes, U256, address};
    use alloy::providers::ProviderBuilder;
    use alloy::sol_types::SolValue;
    use alloy::transports::mock::Asserter;
    use supply_core::domain::InvalidData;

    use super::*;

    /// Answers `name()`, `symbol()`, and `decimals()`, in that order.
    fn answering(decimals: u64) -> BlockchainTokenMetadataProvider<impl Provider> {
        let asserter = Asserter::new();
        asserter.push_success(&Bytes::from("Supply".to_owned().abi_encode()));
        asserter.push_success(&Bytes::from("SUPPLY".to_owned().abi_encode()));
        asserter.push_success(&Bytes::from(U256::from(decimals).abi_encode()));

        let provider = ProviderBuilder::new().connect_mocked_client(asserter);
        BlockchainTokenMetadataProvider::new(BlockchainClient::new(
            Arc::new(provider),
            Duration::from_secs(5),
        ))
    }

    const TOKEN: Address = address!("0xe7f1725E7734CE288F8367e1Bb143E90bb3F0512");

    #[tokio::test]
    async fn reads_the_name_symbol_and_decimals() {
        let token = answering(18).fetch_token_metadata(TOKEN).await.unwrap();

        assert_eq!(
            (token.name(), token.symbol(), token.decimals()),
            ("Supply", "SUPPLY", 18)
        );
    }

    #[tokio::test]
    async fn rejects_a_token_with_more_decimals_than_a_u256_holds() {
        let result = answering(78).fetch_token_metadata(TOKEN).await;

        assert!(matches!(
            result,
            Err(SupplyError::InvalidData(InvalidData::TooManyDecimals {
                decimals: 78,
                ..
            }))
        ));
    }
}
