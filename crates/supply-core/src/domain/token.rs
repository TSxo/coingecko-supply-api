use std::fmt::Display;

use alloy_primitives::Address;

use super::InvalidData;

/// An ERC-20 token: its address and metadata.
///
/// Its decimals never exceed [`Token::MAX_DECIMALS`], so every amount of the
/// token can be written out in whole tokens.
#[derive(Debug, Clone)]
pub struct Token {
    name: String,
    symbol: String,
    address: Address,
    decimals: u8,
}

impl Token {
    /// The most decimals a token may have: one whole token, `10^decimals`
    /// base units, must fit in a `U256`, which holds just over `10^77`.
    pub const MAX_DECIMALS: u8 = 77;

    /// Creates a token from its metadata and address.
    ///
    /// # Errors
    ///
    /// Returns [`InvalidData::TooManyDecimals`] if `decimals` exceeds
    /// [`Token::MAX_DECIMALS`], so a token that could never be reported fails
    /// once, at startup, rather than on every request.
    pub fn new(
        name: impl Into<String>,
        symbol: impl Into<String>,
        address: Address,
        decimals: u8,
    ) -> Result<Self, InvalidData> {
        if decimals > Self::MAX_DECIMALS {
            return Err(InvalidData::TooManyDecimals {
                token: address,
                decimals,
            });
        }

        Ok(Self {
            name: name.into(),
            symbol: symbol.into(),
            address,
            decimals,
        })
    }

    /// The token's name, such as `"Supply"`.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The token's symbol, such as `"SUPPLY"`.
    #[must_use]
    pub fn symbol(&self) -> &str {
        &self.symbol
    }

    /// The token contract's address.
    #[must_use]
    pub const fn address(&self) -> Address {
        self.address
    }

    /// How many decimal places one whole token has.
    #[must_use]
    pub const fn decimals(&self) -> u8 {
        self.decimals
    }
}

/// Formats the token as `name (symbol) - decimals decimals: address`.
///
/// # Examples
///
/// ```
/// use alloy_primitives::address;
/// use supply_core::domain::Token;
///
/// let address = address!("0xe7f1725E7734CE288F8367e1Bb143E90bb3F0512");
/// let token = Token::new("Supply", "SUPPLY", address, 18)?;
///
/// assert_eq!(
///     token.to_string(),
///     "Supply (SUPPLY) - 18 decimals: 0xe7f1725E7734CE288F8367e1Bb143E90bb3F0512"
/// );
/// # Ok::<(), supply_core::domain::InvalidData>(())
/// ```
impl Display for Token {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{} ({}) - {} decimals: {}",
            self.name, self.symbol, self.decimals, self.address
        )
    }
}

#[cfg(test)]
mod tests {
    use alloy_primitives::address;

    use super::*;

    const ADDRESS: Address = address!("0xe7f1725E7734CE288F8367e1Bb143E90bb3F0512");

    #[test]
    fn accepts_up_to_the_most_decimals_a_u256_holds() {
        let token = Token::new("Supply", "SUPPLY", ADDRESS, Token::MAX_DECIMALS).unwrap();

        assert_eq!(token.decimals(), 77);
    }

    #[test]
    fn rejects_more_decimals_than_a_u256_holds() {
        let result = Token::new("Supply", "SUPPLY", ADDRESS, Token::MAX_DECIMALS + 1);

        assert_eq!(
            result.unwrap_err(),
            InvalidData::TooManyDecimals {
                token: ADDRESS,
                decimals: 78
            }
        );
    }
}
