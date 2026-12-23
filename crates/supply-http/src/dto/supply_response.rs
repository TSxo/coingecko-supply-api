use alloy_primitives::U256;
use alloy_primitives::utils::format_units;
use serde::Serialize;
use thiserror::Error;
use utoipa::ToSchema;

/// An amount that cannot be written out with the token's decimals.
///
/// This is an HTTP adapter error, not a domain one: the stored supply is valid,
/// only its JSON form failed. The core already rejects tokens with more than
/// [`Token::MAX_DECIMALS`](supply_core::domain::Token::MAX_DECIMALS), so this
/// is a safety net.
#[derive(Debug, Error, PartialEq, Eq)]
#[error("cannot format an amount with {decimals} decimals: a U256 holds at most 77")]
pub struct FormatError {
    /// The token's decimals, as stored.
    pub decimals: u8,
}

/// The JSON body of the supply endpoints: `{"result": "<amount>"}`.
///
/// CoinGecko asks for a JSON endpoint with decimals included. The amount is
/// formatted from base units with every one of the token's decimal places, so
/// no precision is lost, for example `"1000.000000000000000000"`.
#[derive(Serialize, Debug, PartialEq, Eq, ToSchema)]
pub struct SupplyResponse {
    /// The amount in whole tokens, with every decimal place of the token.
    #[schema(example = "1500000000.000000000000000000")]
    result: String,
}

impl SupplyResponse {
    /// Formats `amount`, in base units, with `decimals` decimal places.
    ///
    /// # Errors
    ///
    /// Returns a [`FormatError`] if `decimals` is above 77, the largest a
    /// `U256` can hold.
    pub fn from_base_units(amount: U256, decimals: u8) -> Result<Self, FormatError> {
        let result = format_units(amount, decimals).map_err(|_| FormatError { decimals })?;

        Ok(Self { result })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The response body's amount for `amount` base units at `decimals`.
    fn format(amount: U256, decimals: u8) -> String {
        SupplyResponse::from_base_units(amount, decimals)
            .unwrap()
            .result
    }

    #[test]
    fn formats_with_every_decimal_place() {
        let amount = U256::from(4_200u64) * U256::from(10u64).pow(U256::from(18u64));

        assert_eq!(format(amount, 18), "4200.000000000000000000");
    }

    #[test]
    fn formats_zero_decimals_and_fractions() {
        assert_eq!(format(U256::from(42), 0), "42.0");
        assert_eq!(format(U256::from(1), 6), "0.000001");
    }

    #[test]
    fn rejects_more_decimals_than_u256_holds() {
        assert_eq!(
            SupplyResponse::from_base_units(U256::from(1), 78),
            Err(FormatError { decimals: 78 })
        );
    }
}
