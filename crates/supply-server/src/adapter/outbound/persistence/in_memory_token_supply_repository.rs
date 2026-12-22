use supply_core::domain::TokenSupply;
use supply_core::port::SupplyError;
use supply_core::port::outbound::TokenSupplyRepository;
use tokio::sync::RwLock;

/// Keeps the current supply in memory, behind a `RwLock`.
///
/// It starts empty, so readers can tell "no supply yet" apart from a supply of
/// zero.
#[derive(Default)]
pub struct InMemoryTokenSupplyRepository {
    token_supply: RwLock<Option<TokenSupply>>,
}

impl InMemoryTokenSupplyRepository {
    /// Creates an empty repository.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a repository that already holds `token_supply`.
    #[must_use]
    pub fn with_supply(token_supply: TokenSupply) -> Self {
        Self {
            token_supply: RwLock::new(Some(token_supply)),
        }
    }
}

impl TokenSupplyRepository for InMemoryTokenSupplyRepository {
    async fn store(&self, supply: TokenSupply) -> Result<(), SupplyError> {
        *self.token_supply.write().await = Some(supply);
        Ok(())
    }

    async fn get_current(&self) -> Result<Option<TokenSupply>, SupplyError> {
        Ok(self.token_supply.read().await.clone())
    }
}

#[cfg(test)]
mod tests {
    use std::time::SystemTime;

    use alloy_primitives::U256;

    use super::*;

    fn supply(total: u64, circulating: u64) -> TokenSupply {
        TokenSupply::new(
            U256::from(total),
            U256::from(circulating),
            18,
            1,
            SystemTime::UNIX_EPOCH,
        )
        .unwrap()
    }

    #[tokio::test]
    async fn a_new_repository_is_empty() {
        let repo = InMemoryTokenSupplyRepository::new();

        assert_eq!(repo.get_current().await.unwrap(), None);
    }

    #[tokio::test]
    async fn store_replaces_the_current_supply() {
        let repo = InMemoryTokenSupplyRepository::with_supply(supply(2_000, 1_000));
        let new_supply = supply(3_000, 2_000);

        repo.store(new_supply.clone()).await.unwrap();

        assert_eq!(repo.get_current().await.unwrap(), Some(new_supply));
    }
}
