use std::time::SystemTime;

use alloy_primitives::{Address, U256};

use crate::domain::{ExcludedSources, SupplyError, SupplySnapshot, Token, TokenSupply};
use crate::port::inbound::TokenSupplyService;
use crate::port::outbound::{TokenMetadataProvider, TokenSupplyProvider, TokenSupplyRepository};

/// Tracks one token's supply: the core's implementation of
/// [`TokenSupplyService`].
///
/// A refresh reads a [`SupplySnapshot`] from the provider, derives the
/// circulating supply with [`circulating_supply`], and stores the result. Reads
/// come from the repository.
pub struct TokenSupplyTracker<S, R> {
    provider: S,
    repository: R,
    token: Token,
    excluded_sources: ExcludedSources,
}

impl<S, R> TokenSupplyTracker<S, R>
where
    S: TokenSupplyProvider,
    R: TokenSupplyRepository,
{
    /// Creates a tracker for the token at `token_address`, reading its name,
    /// symbol, and decimals from `metadata` first. See [`Self::new`] for the
    /// other arguments.
    ///
    /// # Errors
    ///
    /// Returns the error from `metadata` if the token cannot be read.
    pub async fn load<M: TokenMetadataProvider>(
        metadata: &M,
        token_address: Address,
        provider: S,
        repository: R,
        excluded_sources: ExcludedSources,
    ) -> Result<Self, SupplyError> {
        let token = metadata.fetch_token_metadata(token_address).await?;

        Ok(Self::new(provider, repository, token, excluded_sources))
    }

    /// Creates a tracker that reports `token`'s supply, reading it from
    /// `provider`, storing it in `repository`, and excluding the balances of
    /// `excluded_sources` from the circulating supply.
    pub const fn new(
        provider: S,
        repository: R,
        token: Token,
        excluded_sources: ExcludedSources,
    ) -> Self {
        Self {
            provider,
            repository,
            token,
            excluded_sources,
        }
    }
}

impl<S, R> TokenSupplyService for TokenSupplyTracker<S, R>
where
    S: TokenSupplyProvider,
    R: TokenSupplyRepository,
{
    async fn refresh(&self) -> Result<TokenSupply, SupplyError> {
        let snapshot = self
            .provider
            .fetch_snapshot(&self.token, &self.excluded_sources.addresses())
            .await?;

        let supply = TokenSupply::new(
            snapshot.total_supply,
            circulating_supply(&snapshot, &self.excluded_sources)?,
            self.token.decimals,
            snapshot.block_number,
            SystemTime::now(),
        )?;

        self.repository.store(supply.clone()).await?;

        Ok(supply)
    }

    async fn current(&self) -> Result<TokenSupply, SupplyError> {
        self.repository
            .get_current()
            .await?
            .ok_or(SupplyError::NotReady)
    }
}

/// Derives the circulating supply: the total supply less the balance of every
/// excluded source.
///
/// # Errors
///
/// Returns [`SupplyError::InvalidData`] if the snapshot does not hold exactly
/// one balance for each excluded source, in any order, if the excluded balances
/// overflow, or if they exceed the total supply. Each of these would otherwise
/// publish a wrong number, so the caller keeps the previous supply instead.
///
/// # Examples
///
/// ```
/// use alloy_primitives::{U256, address};
/// use supply_core::domain::{ExcludedSources, Source, SupplyError, SupplySnapshot};
/// use supply_core::service::circulating_supply;
///
/// let sink = address!("0x5FbDB2315678afecb367f032d93F642f64180aa3");
/// let sources = ExcludedSources::new(vec![Source::new("Sink", sink)])?;
///
/// // An excluded balance larger than the total supply is rejected.
/// let snapshot = SupplySnapshot {
///     block_number: 7,
///     total_supply: U256::from(100),
///     balances: vec![(sink, U256::from(101))],
/// };
///
/// assert!(matches!(
///     circulating_supply(&snapshot, &sources),
///     Err(SupplyError::InvalidData(_))
/// ));
/// # Ok::<(), SupplyError>(())
/// ```
pub fn circulating_supply(
    snapshot: &SupplySnapshot,
    sources: &ExcludedSources,
) -> Result<U256, SupplyError> {
    // The same addresses, each as often, in any order: a missing, extra,
    // repeated, or unknown balance makes the sorted lists differ.
    let mut expected = sources.addresses();
    let mut returned: Vec<_> = snapshot.balances.iter().map(|(a, _)| *a).collect();
    expected.sort_unstable();
    returned.sort_unstable();

    if returned != expected {
        return Err(SupplyError::InvalidData(format!(
            "expected one balance for each of {} excluded sources, received {}",
            expected.len(),
            returned.len()
        )));
    }

    let excluded = snapshot
        .balances
        .iter()
        .try_fold(U256::ZERO, |sum, (_, balance)| sum.checked_add(*balance))
        .ok_or_else(|| SupplyError::InvalidData("excluded balances overflow".into()))?;

    snapshot.total_supply.checked_sub(excluded).ok_or_else(|| {
        SupplyError::InvalidData(format!(
            "excluded balances ({excluded}) exceed the total supply ({}) at block {}",
            snapshot.total_supply, snapshot.block_number
        ))
    })
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use alloy_primitives::{Address, address};

    use super::*;
    use crate::domain::Source;

    /// Returns a fixed snapshot, or fails every call.
    struct MockProvider {
        snapshot: Option<SupplySnapshot>,
    }

    impl MockProvider {
        const fn returning(snapshot: SupplySnapshot) -> Self {
            Self {
                snapshot: Some(snapshot),
            }
        }

        const fn failing() -> Self {
            Self { snapshot: None }
        }
    }

    #[expect(clippy::unused_async_trait_impl, reason = "a mock: nothing to await")]
    impl TokenSupplyProvider for MockProvider {
        async fn fetch_snapshot(
            &self,
            _token: &Token,
            _holders: &[Address],
        ) -> Result<SupplySnapshot, SupplyError> {
            self.snapshot.clone().ok_or_else(|| {
                SupplyError::upstream(std::io::Error::other("simulated RPC failure"))
            })
        }
    }

    /// Stores the supply in memory, or fails every call.
    struct MockRepository {
        stored: Mutex<Option<TokenSupply>>,
        fails: bool,
    }

    impl MockRepository {
        const fn working() -> Self {
            Self {
                stored: Mutex::new(None),
                fails: false,
            }
        }

        const fn failing() -> Self {
            Self {
                stored: Mutex::new(None),
                fails: true,
            }
        }
    }

    #[expect(clippy::unused_async_trait_impl, reason = "a mock: nothing to await")]
    impl TokenSupplyRepository for MockRepository {
        async fn store(&self, supply: TokenSupply) -> Result<(), SupplyError> {
            if self.fails {
                return Err(SupplyError::Storage("simulated store failure".into()));
            }

            *self.stored.lock().unwrap() = Some(supply);
            Ok(())
        }

        async fn get_current(&self) -> Result<Option<TokenSupply>, SupplyError> {
            if self.fails {
                return Err(SupplyError::Storage("simulated read failure".into()));
            }

            Ok(self.stored.lock().unwrap().clone())
        }
    }

    const SINK: Address = address!("0x00000000000000000000000000000000000000aa");
    const TREASURY: Address = address!("0x00000000000000000000000000000000000000bb");

    fn token() -> Token {
        let address = address!("0xe7f1725E7734CE288F8367e1Bb143E90bb3F0512");
        Token::new("Supply", "SUPPLY", address, 18)
    }

    fn sources(addresses: &[Address]) -> ExcludedSources {
        let sources = addresses
            .iter()
            .enumerate()
            .map(|(i, a)| Source::new(format!("source {i}"), *a))
            .collect();

        ExcludedSources::new(sources).unwrap()
    }

    /// A snapshot at block 100, with amounts in base units.
    fn snapshot(total: u64, balances: &[(Address, u64)]) -> SupplySnapshot {
        SupplySnapshot {
            block_number: 100,
            total_supply: U256::from(total),
            balances: balances.iter().map(|&(a, b)| (a, U256::from(b))).collect(),
        }
    }

    /// The circulating supply of `snapshot(total, balances)`, excluding
    /// `holders`.
    fn circulating(
        total: u64,
        balances: &[(Address, u64)],
        holders: &[Address],
    ) -> Result<U256, SupplyError> {
        circulating_supply(&snapshot(total, balances), &sources(holders))
    }

    /// A tracker for `token()` that excludes `holders`.
    fn service(
        provider: MockProvider,
        repository: MockRepository,
        holders: &[Address],
    ) -> TokenSupplyTracker<MockProvider, MockRepository> {
        TokenSupplyTracker::new(provider, repository, token(), sources(holders))
    }

    #[test]
    fn circulating_supply_subtracts_every_excluded_balance() {
        let cases = [
            // (total, balances, expected circulating)
            (1_000, vec![], 1_000),
            (1_000, vec![(SINK, 100)], 900),
            (1_000, vec![(SINK, 100), (TREASURY, 250)], 650),
            (1_000, vec![(SINK, 1_000)], 0),
            (1_000, vec![(SINK, 0), (TREASURY, 0)], 1_000),
        ];

        for (total, balances, expected) in cases {
            let holders: Vec<_> = balances.iter().map(|&(a, _)| a).collect();

            let result = circulating(total, &balances, &holders);

            assert_eq!(
                result.unwrap(),
                U256::from(expected),
                "{total}, {balances:?}"
            );
        }
    }

    #[test]
    fn circulating_supply_rejects_balances_above_the_total() {
        let result = circulating(100, &[(SINK, 150)], &[SINK]);

        assert!(matches!(result, Err(SupplyError::InvalidData(_))));
    }

    #[test]
    fn circulating_supply_rejects_balances_that_overflow() {
        let snapshot = SupplySnapshot {
            block_number: 100,
            total_supply: U256::MAX,
            balances: vec![(SINK, U256::MAX), (TREASURY, U256::from(1))],
        };

        let result = circulating_supply(&snapshot, &sources(&[SINK, TREASURY]));

        assert!(matches!(result, Err(SupplyError::InvalidData(_))));
    }

    #[test]
    fn circulating_supply_rejects_a_snapshot_missing_a_balance() {
        let result = circulating(1_000, &[(SINK, 100)], &[SINK, TREASURY]);

        assert!(matches!(result, Err(SupplyError::InvalidData(_))));
    }

    #[test]
    fn circulating_supply_accepts_balances_in_any_order() {
        let result = circulating(1_000, &[(TREASURY, 250), (SINK, 100)], &[SINK, TREASURY]);

        assert_eq!(result.unwrap(), U256::from(650));
    }

    #[test]
    fn circulating_supply_rejects_a_repeated_balance() {
        // As many balances as sources, but one source counted twice.
        let result = circulating(1_000, &[(SINK, 100), (SINK, 100)], &[SINK, TREASURY]);

        assert!(matches!(result, Err(SupplyError::InvalidData(_))));
    }

    #[test]
    fn circulating_supply_rejects_balances_for_other_addresses() {
        let result = circulating(1_000, &[(TREASURY, 100)], &[SINK]);

        assert!(matches!(result, Err(SupplyError::InvalidData(_))));
    }

    #[tokio::test]
    async fn refresh_stores_and_returns_the_derived_supply() {
        let service = service(
            MockProvider::returning(snapshot(1_000, &[(SINK, 100)])),
            MockRepository::working(),
            &[SINK],
        );

        let supply = service.refresh().await.unwrap();

        assert_eq!(supply.total(), U256::from(1_000));
        assert_eq!(supply.circulating(), U256::from(900));
        assert_eq!(supply.decimals(), 18);
        assert_eq!(supply.block_number(), 100);
        assert_eq!(service.current().await.unwrap(), supply);
    }

    #[tokio::test]
    async fn refresh_keeps_the_previous_supply_when_the_data_is_invalid() {
        let good = service(
            MockProvider::returning(snapshot(1_000, &[(SINK, 100)])),
            MockRepository::working(),
            &[SINK],
        );
        let stored = good.refresh().await.unwrap();

        // The same repository, now fed a snapshot whose balance exceeds the
        // total.
        let bad = TokenSupplyTracker::new(
            MockProvider::returning(snapshot(100, &[(SINK, 150)])),
            good.repository,
            token(),
            sources(&[SINK]),
        );

        let result = bad.refresh().await;

        assert!(matches!(result, Err(SupplyError::InvalidData(_))));
        assert_eq!(bad.current().await.unwrap(), stored);
    }

    #[tokio::test]
    async fn refresh_propagates_provider_errors_without_storing() {
        let service = service(MockProvider::failing(), MockRepository::working(), &[SINK]);

        let result = service.refresh().await;

        assert!(matches!(result, Err(SupplyError::Upstream(_))));
        assert!(matches!(
            service.current().await,
            Err(SupplyError::NotReady)
        ));
    }

    #[tokio::test]
    async fn refresh_propagates_repository_errors() {
        let service = service(
            MockProvider::returning(snapshot(1_000, &[])),
            MockRepository::failing(),
            &[],
        );

        let result = service.refresh().await;

        assert!(matches!(result, Err(SupplyError::Storage(_))));
    }

    /// Returns `token()` for any address.
    struct MockMetadata;

    #[expect(clippy::unused_async_trait_impl, reason = "a mock: nothing to await")]
    impl TokenMetadataProvider for MockMetadata {
        async fn fetch_token_metadata(
            &self,
            _token_address: Address,
        ) -> Result<Token, SupplyError> {
            Ok(token())
        }
    }

    #[tokio::test]
    async fn load_reads_the_token_metadata_first() {
        let tracker = TokenSupplyTracker::load(
            &MockMetadata,
            token().address,
            MockProvider::returning(snapshot(1_000, &[])),
            MockRepository::working(),
            sources(&[]),
        )
        .await
        .unwrap();

        assert_eq!(tracker.refresh().await.unwrap().decimals(), 18);
    }

    #[tokio::test]
    async fn current_is_not_ready_before_the_first_refresh() {
        let service = service(MockProvider::failing(), MockRepository::working(), &[SINK]);

        assert!(matches!(
            service.current().await,
            Err(SupplyError::NotReady)
        ));
    }

    #[tokio::test]
    async fn current_propagates_repository_errors() {
        let service = service(MockProvider::failing(), MockRepository::failing(), &[SINK]);

        assert!(matches!(
            service.current().await,
            Err(SupplyError::Storage(_))
        ));
    }
}
