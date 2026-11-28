use serde::Deserialize;

/// The admin listener's settings, from the `[admin]` table.
#[derive(Deserialize, Debug, Clone)]
pub struct AdminConfig {
    /// The address to bind, such as `0.0.0.0`.
    pub host: String,

    /// The port to bind. Keep it off the public network.
    pub port: u16,
}
