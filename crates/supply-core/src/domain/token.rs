use std::fmt::Display;

use alloy_primitives::Address;

/// An ERC-20 token: its address and metadata.
#[derive(Debug, Clone)]
pub struct Token {
    /// The token's name, such as `"Supply"`.
    pub name: String,

    /// The token's symbol, such as `"SUPPLY"`.
    pub symbol: String,

    /// The token contract's address.
    pub address: Address,

    /// How many decimal places one whole token has.
    pub decimals: u8,
}

impl Token {
    /// Creates a token from its metadata and address.
    pub fn new(
        name: impl Into<String>,
        symbol: impl Into<String>,
        address: Address,
        decimals: u8,
    ) -> Self {
        Self {
            name: name.into(),
            symbol: symbol.into(),
            address,
            decimals,
        }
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
/// let token = Token::new("Supply", "SUPPLY", address, 18);
///
/// assert_eq!(
///     token.to_string(),
///     "Supply (SUPPLY) - 18 decimals: 0xe7f1725E7734CE288F8367e1Bb143E90bb3F0512"
/// );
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
