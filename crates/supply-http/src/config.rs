use serde::Deserialize;

/// The HTTP server's settings, from the `[server]` table.
#[derive(Deserialize, Debug, Clone)]
pub struct ServerConfig {
    /// The address to bind, such as `0.0.0.0`.
    pub host: String,

    /// The port to bind. `0` binds a free port, which tests use.
    pub port: u16,

    /// Seconds a request may take before it is answered with `503 Service
    /// Unavailable`.
    pub request_timeout: u64,

    /// How many requests may be in flight before new ones are answered with
    /// `503 Service Unavailable`.
    pub max_concurrent_requests: usize,
}
