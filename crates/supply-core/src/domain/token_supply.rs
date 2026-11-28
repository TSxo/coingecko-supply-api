use std::fmt::Display;
use std::time::{Duration, SystemTime};

use alloy_primitives::U256;

use super::error::SupplyError;

/// A token's total and circulating supply at one block.
///
/// The circulating supply never exceeds the total:
///
/// Amounts are raw base units. Formatting for display, using `decimals`, is a
/// concern of the driving adapter, for example the HTTP response.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TokenSupply {
    total: U256,
    circulating: U256,
    decimals: u8,
    block_number: u64,
    fetched_at: SystemTime,
}

impl TokenSupply {
    /// Creates a supply of `total` and `circulating` base units, read at
    /// `block_number` and fetched at `fetched_at`.
    ///
    /// # Errors
    ///
    /// Returns [`SupplyError::InvalidData`] if `circulating` exceeds `total`.
    pub fn new(
        total: U256,
        circulating: U256,
        decimals: u8,
        block_number: u64,
        fetched_at: SystemTime,
    ) -> Result<Self, SupplyError> {
        if circulating > total {
            return Err(SupplyError::InvalidData(format!(
                "circulating supply ({circulating}) exceeds the total supply ({total})"
            )));
        }

        Ok(Self {
            total,
            circulating,
            decimals,
            block_number,
            fetched_at,
        })
    }

    /// The total supply, in base units.
    #[must_use]
    pub const fn total(&self) -> U256 {
        self.total
    }

    /// The circulating supply, in base units: the total less every excluded
    /// balance.
    #[must_use]
    pub const fn circulating(&self) -> U256 {
        self.circulating
    }

    /// The token's decimal places.
    #[must_use]
    pub const fn decimals(&self) -> u8 {
        self.decimals
    }

    /// The block at which the supply was read.
    #[must_use]
    pub const fn block_number(&self) -> u64 {
        self.block_number
    }

    /// When the supply was read, by the service's clock.
    #[must_use]
    pub const fn fetched_at(&self) -> SystemTime {
        self.fetched_at
    }

    /// How old the supply is at `now`. A fetch time after `now` counts as
    /// zero, so clock skew cannot make a supply look stale.
    #[must_use]
    pub fn age(&self, now: SystemTime) -> Duration {
        now.duration_since(self.fetched_at).unwrap_or_default()
    }

    /// Whether the supply is older than `max_age` at `now`, and so should no
    /// longer count as current.
    #[must_use]
    pub fn is_stale(&self, max_age: Duration, now: SystemTime) -> bool {
        self.age(now) > max_age
    }
}

/// Formats the supply in base units, as `[block N] total: T, circulating: C`.
///
/// # Examples
///
/// ```
/// use std::time::SystemTime;
///
/// use alloy_primitives::U256;
/// use supply_core::domain::TokenSupply;
///
/// let supply = TokenSupply::new(
///     U256::from(1000),
///     U256::from(900),
///     2,
///     7,
///     SystemTime::UNIX_EPOCH,
/// )?;
///
/// assert_eq!(
///     supply.to_string(),
///     "[block 7] total: 1000, circulating: 900"
/// );
/// # Ok::<(), supply_core::domain::SupplyError>(())
/// ```
impl Display for TokenSupply {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "[block {}] total: {}, circulating: {}",
            self.block_number, self.total, self.circulating
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A supply of `total` and `circulating` base units.
    fn supply_of(total: u64, circulating: u64) -> Result<TokenSupply, SupplyError> {
        TokenSupply::new(
            U256::from(total),
            U256::from(circulating),
            18,
            1,
            SystemTime::UNIX_EPOCH,
        )
    }

    /// When `fetched_supply()` was fetched.
    fn fetched() -> SystemTime {
        SystemTime::UNIX_EPOCH + Duration::from_secs(1_000)
    }

    fn fetched_supply() -> TokenSupply {
        TokenSupply::new(U256::from(10), U256::from(5), 18, 1, fetched()).unwrap()
    }

    #[test]
    fn rejects_a_circulating_supply_above_the_total() {
        assert!(matches!(supply_of(5, 6), Err(SupplyError::InvalidData(_))));
    }

    #[test]
    fn accepts_a_circulating_supply_equal_to_the_total() {
        assert!(supply_of(5, 5).is_ok());
    }

    #[test]
    fn is_stale_only_once_older_than_the_limit() {
        let supply = fetched_supply();
        let limit = Duration::from_secs(60);

        assert!(!supply.is_stale(limit, fetched() + limit));
        assert!(supply.is_stale(limit, fetched() + limit + Duration::from_secs(1)));
    }

    #[test]
    fn a_fetch_time_in_the_future_is_fresh() {
        let supply = fetched_supply();
        let earlier = fetched() - Duration::from_secs(1);

        assert_eq!(supply.age(earlier), Duration::ZERO);
        assert!(!supply.is_stale(Duration::ZERO, earlier));
    }
}
