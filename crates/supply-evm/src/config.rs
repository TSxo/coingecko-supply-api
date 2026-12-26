use serde::Deserialize;

/// The blockchain connection's settings, from the `[blockchain]` table.
#[derive(Deserialize, Debug, Clone)]
pub struct BlockchainConfig {
    /// The JSON-RPC endpoint to read from.
    pub rpc_url: String,

    /// The chain the RPC must be on. Checked at startup.
    pub chain_id: u64,

    /// Seconds a supply or metadata read may take, across all of its RPC
    /// calls and retries, before it fails.
    pub rpc_timeout: u64,

    /// How many times a rate-limited or transient RPC error is retried, with
    /// exponential backoff.
    pub max_retries: u32,

    /// The first retry's backoff, in milliseconds. It doubles with each retry.
    pub initial_backoff_ms: u64,

    /// The RPC provider's request budget, in compute units per second, which
    /// the retry backoff respects. Match it to your provider's plan.
    pub compute_units_per_second: u64,
}
