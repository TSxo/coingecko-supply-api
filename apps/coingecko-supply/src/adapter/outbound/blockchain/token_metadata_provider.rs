use alloy::primitives::Address;
use alloy::providers::Provider;
use supply_core::domain::{SupplyError, Token};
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

        Ok(Token::new(
            name.map_err(SupplyError::upstream)?,
            symbol.map_err(SupplyError::upstream)?,
            token_address,
            decimals.map_err(SupplyError::upstream)?,
        ))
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
