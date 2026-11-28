use std::collections::HashSet;

use alloy_primitives::Address;

use super::error::SupplyError;

/// A named address whose balance is excluded from the circulating supply, such
/// as a treasury or a locked allocation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Source {
    /// The name of the source, used in logs.
    pub name: String,

    /// The address whose balance is excluded.
    pub address: Address,
}

impl Source {
    /// Creates a source named `name` for `address`.
    pub fn new(name: impl Into<String>, address: Address) -> Self {
        Self {
            name: name.into(),
            address,
        }
    }
}

/// The sources excluded from the circulating supply, with no address listed
/// twice.
///
/// Listing an address twice would subtract its balance twice, so the list is
/// validated when it is created.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ExcludedSources(Vec<Source>);

impl ExcludedSources {
    /// Creates the list of excluded sources.
    ///
    /// # Errors
    ///
    /// Returns [`SupplyError::InvalidData`] if two sources share an address.
    pub fn new(sources: Vec<Source>) -> Result<Self, SupplyError> {
        let mut seen = HashSet::with_capacity(sources.len());

        for source in &sources {
            if !seen.insert(source.address) {
                return Err(SupplyError::InvalidData(format!(
                    "excluded source address {} is listed more than once",
                    source.address
                )));
            }
        }

        Ok(Self(sources))
    }

    /// Returns the sources, in configuration order.
    #[must_use]
    pub fn sources(&self) -> &[Source] {
        &self.0
    }

    /// Returns the addresses of the sources, in configuration order.
    #[must_use]
    pub fn addresses(&self) -> Vec<Address> {
        self.0.iter().map(|s| s.address).collect()
    }
}

#[cfg(test)]
mod tests {
    use alloy_primitives::address;

    use super::*;

    #[test]
    fn rejects_a_duplicate_address() {
        let a = address!("0x00000000000000000000000000000000000000aa");

        let result = ExcludedSources::new(vec![Source::new("one", a), Source::new("two", a)]);

        assert!(matches!(result, Err(SupplyError::InvalidData(_))));
    }

    #[test]
    fn keeps_distinct_addresses_in_order() {
        let a = address!("0x00000000000000000000000000000000000000aa");
        let b = address!("0x00000000000000000000000000000000000000bb");

        let sources =
            ExcludedSources::new(vec![Source::new("one", a), Source::new("two", b)]).unwrap();

        assert_eq!(sources.addresses(), vec![a, b]);
    }
}
