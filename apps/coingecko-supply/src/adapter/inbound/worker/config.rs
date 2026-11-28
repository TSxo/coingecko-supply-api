use serde::Deserialize;

/// The refresh worker's settings, from the `[worker]` table.
#[derive(Deserialize, Debug)]
pub struct WorkerConfig {
    /// Seconds between refreshes.
    pub update_interval: u64,
}
