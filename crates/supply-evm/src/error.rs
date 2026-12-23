use supply_core::port::{BoxError, SupplyError};
use thiserror::Error;

/// Why [`connect`](crate::connect) could not set up the client.
///
/// These are startup errors of this adapter, not domain errors: `connect` is
/// called by the composition root, not through a port.
#[derive(Debug, Error)]
pub enum ConnectError {
    /// `blockchain.rpc_url` is not a valid URL. The URL itself is left out of
    /// the message, because RPC URLs often carry an API key.
    #[error("blockchain.rpc_url is not a valid URL")]
    InvalidUrl(#[source] BoxError),

    /// The chain ID could not be read from the RPC.
    #[error("could not read the chain ID from the RPC")]
    ChainId(#[source] SupplyError),

    /// The RPC is on a different chain than `blockchain.chain_id`.
    #[error("the RPC is on chain {actual}, but blockchain.chain_id is {expected}")]
    WrongChain {
        /// The configured chain.
        expected: u64,

        /// The chain the RPC reported.
        actual: u64,
    },
}
