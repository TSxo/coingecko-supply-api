//! Integration tests against a real local chain.
//!
//! Each test starts its own Anvil node, deploys the real `SupplySink` and
//! `SupplyToken` from `contracts/`, and runs the real blockchain adapters, and
//! the full core refresh, against them. They need the `anvil` binary from
//! Foundry on `PATH`.
//!
//! This crate depends only on the core, so the full refresh stores into a small
//! repository defined here rather than the binary's in-memory one.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use alloy::primitives::{Address, U64, U256};
use alloy::providers::{Provider, ProviderBuilder, ProviderCall, RootProvider};
use alloy::rpc::client::NoParams;
use alloy::sol;
use supply_core::domain::{ExcludedSources, Source, Token, TokenSupply};
use supply_core::port::SupplyError;
use supply_core::port::inbound::RefreshSupply;
use supply_core::port::outbound::{
    TokenMetadataProvider, TokenSupplyProvider, TokenSupplyRepository,
};
use supply_core::service::TokenSupplyTracker;
use supply_evm::{
    BlockchainClient, BlockchainTokenMetadataProvider, BlockchainTokenSupplyProvider,
};

// Built from contracts/ by `just fixtures`.
sol!(
    #[sol(rpc)]
    SupplySink,
    "tests/fixtures/SupplySink.json"
);
sol!(
    #[sol(rpc)]
    SupplyToken,
    "tests/fixtures/SupplyToken.json"
);

const TIMEOUT: Duration = Duration::from_secs(10);

/// Keeps the latest supply in memory, for the full refresh.
#[derive(Default)]
struct MemoryRepository(Mutex<Option<TokenSupply>>);

#[expect(
    clippy::unused_async_trait_impl,
    reason = "in memory: nothing to await"
)]
impl TokenSupplyRepository for MemoryRepository {
    async fn store(&self, supply: TokenSupply) -> Result<(), SupplyError> {
        *self.0.lock().unwrap() = Some(supply);
        Ok(())
    }

    async fn get_current(&self) -> Result<Option<TokenSupply>, SupplyError> {
        Ok(self.0.lock().unwrap().clone())
    }
}

/// Whole tokens, in base units, for an 18-decimal token.
fn tokens(n: u64) -> U256 {
    U256::from(n) * U256::from(10u64).pow(U256::from(18u64))
}

/// A token deployed the way `contracts/script/DeploySupply.s.sol` deploys it:
/// a sink first, then the token, which mints 900,000 to the deployer and
/// 100,000 to the sink.
struct Deployment<P> {
    provider: Arc<P>,
    client: BlockchainClient<P>,
    sink: Address,
    token: Token,
}

impl<P: Provider> Deployment<P> {
    fn supply_provider(&self) -> BlockchainTokenSupplyProvider<P> {
        BlockchainTokenSupplyProvider::new(self.client.clone())
    }

    fn metadata_provider(&self) -> BlockchainTokenMetadataProvider<P> {
        BlockchainTokenMetadataProvider::new(self.client.clone())
    }
}

/// Reports `block` as the latest, although the chain has moved on: what a
/// refresh sees when a block is mined between its first call and the rest.
struct StuckAt<P> {
    provider: Arc<P>,
    block: u64,
}

impl<P: Provider> Provider for StuckAt<P> {
    fn root(&self) -> &RootProvider {
        self.provider.root()
    }

    fn get_block_number(&self) -> ProviderCall<NoParams, U64, u64> {
        ProviderCall::ready(Ok(self.block))
    }
}

async fn deploy() -> Deployment<impl Provider + Clone> {
    let provider = Arc::new(ProviderBuilder::new().connect_anvil_with_wallet());
    let client = BlockchainClient::new(provider.clone(), TIMEOUT);

    let sink = *SupplySink::deploy(provider.clone())
        .await
        .unwrap()
        .address();

    let token = *SupplyToken::deploy(provider.clone(), sink)
        .await
        .unwrap()
        .address();

    let token = BlockchainTokenMetadataProvider::new(client.clone())
        .fetch_token_metadata(token)
        .await
        .unwrap();

    Deployment {
        provider,
        client,
        sink,
        token,
    }
}

#[tokio::test]
async fn reads_token_metadata_from_the_chain() {
    let deployment = deploy().await;

    assert_eq!(deployment.token.name(), "Supply");
    assert_eq!(deployment.token.symbol(), "SUPPLY");
    assert_eq!(deployment.token.decimals(), 18);
}

#[tokio::test]
async fn a_refresh_derives_the_circulating_supply_from_the_chain() {
    let deployment = deploy().await;

    let service = TokenSupplyTracker::load(
        &deployment.metadata_provider(),
        deployment.token.address(),
        deployment.supply_provider(),
        MemoryRepository::default(),
        ExcludedSources::new(vec![Source::new("Sink", deployment.sink)]).unwrap(),
    )
    .await
    .unwrap();

    let supply = service.refresh().await.unwrap();

    assert_eq!(supply.total(), tokens(1_000_000));
    assert_eq!(supply.circulating(), tokens(900_000));
    assert_eq!(supply.decimals(), 18);
    assert!(supply.block_number() > 0);
}

#[tokio::test]
async fn every_read_uses_the_block_fetched_first() {
    let deployment = deploy().await;
    let sink = deployment.sink;
    let deployed_at = deployment.provider.get_block_number().await.unwrap();

    SupplyToken::new(deployment.token.address(), deployment.provider.clone())
        .transfer(sink, tokens(50))
        .send()
        .await
        .unwrap()
        .watch()
        .await
        .unwrap();

    let stuck_at = |block| {
        let provider = StuckAt {
            provider: deployment.provider.clone(),
            block,
        };
        BlockchainTokenSupplyProvider::new(BlockchainClient::new(Arc::new(provider), TIMEOUT))
    };

    // The balance from before the transfer, not the latest.
    let snapshot = stuck_at(deployed_at)
        .fetch_snapshot(&deployment.token, &[sink])
        .await
        .unwrap();
    assert_eq!(snapshot.block_number, deployed_at);
    assert_eq!(snapshot.balances, vec![(sink, tokens(100_000))]);

    // The total never changes once deployed, so read it at a block before the
    // token existed: only a read at the latest block could succeed.
    let result = stuck_at(0).fetch_snapshot(&deployment.token, &[]).await;
    assert!(
        matches!(result, Err(SupplyError::Upstream(_))),
        "{result:?}"
    );
}

#[tokio::test]
async fn each_snapshot_reads_the_total_and_balances_at_one_block() {
    let deployment = deploy().await;
    let reader = deployment.supply_provider();
    let sink = deployment.sink;
    let holders = [sink];
    let read = || reader.fetch_snapshot(&deployment.token, &holders);

    let before = read().await.unwrap();

    // The deployer locks 50 more tokens; Anvil mines one block per transaction.
    SupplyToken::new(deployment.token.address(), deployment.provider.clone())
        .transfer(sink, tokens(50))
        .send()
        .await
        .unwrap()
        .watch()
        .await
        .unwrap();

    let after = read().await.unwrap();

    assert_eq!(before.total_supply, tokens(1_000_000));
    assert_eq!(before.balances, vec![(sink, tokens(100_000))]);
    assert_eq!(after.block_number, before.block_number + 1);
    assert_eq!(
        after.total_supply,
        tokens(1_000_000),
        "a transfer moves supply"
    );
    assert_eq!(after.balances, vec![(sink, tokens(100_050))]);
}
