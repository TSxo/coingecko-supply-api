use std::path::Path;

use alloy_primitives::Address;
use anyhow::{Context, Result, ensure};
use serde::Deserialize;
use supply_core::domain::{ExcludedSources, Source};
use supply_evm::BlockchainConfig;
use supply_http::ServerConfig;

use super::environment::Environment;
use crate::adapter::inbound::admin::AdminConfig;
use crate::adapter::inbound::worker::WorkerConfig;

/// The whole configuration, as loaded from the TOML layers.
///
/// Each adapter owns its own configuration type. The root configuration only
/// combines them with the application-wide settings, so that `bootstrap` can
/// hand each adapter its part.
#[derive(Deserialize, Debug)]
pub struct Config {
    /// The address of the token whose supply is reported.
    pub token: Address,

    /// Seconds the servers and the worker get to stop after a shutdown signal,
    /// before the process exits anyway. Keep it below the orchestrator's grace
    /// period, such as Kubernetes' `terminationGracePeriodSeconds`.
    pub shutdown_timeout: u64,

    /// HTTP server configuration.
    pub server: ServerConfig,

    /// Refresh worker configuration.
    pub worker: WorkerConfig,

    /// Admin listener configuration, for `/metrics`.
    pub admin: AdminConfig,

    /// Blockchain connection configuration.
    pub blockchain: BlockchainConfig,

    /// The sources to exclude from circulating supply. `base.toml` leaves it
    /// out, so an environment that does not set it fails to load.
    pub excluded_sources: Vec<SourceConfig>,
}

/// An excluded source as written in the configuration file.
///
/// The configuration layer owns this type and maps it into the domain
/// [`Source`], so the domain does not depend on `serde`.
#[derive(Deserialize, Debug, Clone)]
pub struct SourceConfig {
    /// The name of the source, used in logs.
    pub name: String,

    /// The address whose balance is excluded.
    pub address: Address,
}

impl From<SourceConfig> for Source {
    fn from(config: SourceConfig) -> Self {
        Self::new(config.name, config.address)
    }
}

impl Config {
    /// Loads application configuration for `environment`.
    ///
    /// The layers below are merged in order, each overriding the ones before:
    ///
    /// 1. `configuration/base.toml`, the shared settings.
    /// 2. `configuration/[environment].toml`, what differs per environment.
    /// 3. Environment variables with prefix `APP_`, using `__` to separate
    ///    nested keys (for example `APP_SERVER__PORT`).
    ///
    /// Paths are relative to the current directory.
    ///
    /// # Errors
    ///
    /// Returns an error if the current directory cannot be determined, either
    /// file cannot be read, or the configuration does not match [`Config`] or
    /// fails [`Config::validate`].
    pub fn load(environment: Environment) -> Result<Self> {
        let directory = std::env::current_dir()
            .context("Failed to determine the current directory")?
            .join("configuration");

        Self::load_from(&directory, environment)
    }

    /// Loads configuration for `environment` from the TOML files in
    /// `directory`, layered as described in [`Config::load`].
    ///
    /// # Errors
    ///
    /// The same as [`Config::load`].
    pub fn load_from(directory: &Path, environment: Environment) -> Result<Self> {
        let base = directory.join("base.toml");
        let overrides = directory.join(format!("{}.toml", environment.as_str()));

        let settings = config::Config::builder()
            .add_source(config::File::from(base.clone()))
            .add_source(config::File::from(overrides.clone()))
            .add_source(
                config::Environment::with_prefix("APP")
                    .prefix_separator("_")
                    .separator("__"),
            )
            .build()
            .with_context(|| {
                format!(
                    "Failed to read {} and {}",
                    base.display(),
                    overrides.display()
                )
            })?;

        let config = settings
            .try_deserialize::<Self>()
            .context("Failed to parse the configuration")?;

        config.validate()?;

        Ok(config)
    }

    /// Checks the settings that would otherwise fail later, or silently.
    ///
    /// A zero in any of these starts a service that looks healthy but cannot
    /// work: every request shed or timed out, every RPC read timed out, or a
    /// refresh loop that never waits.
    ///
    /// # Errors
    ///
    /// Returns an error if a timeout, the refresh interval, the request limit,
    /// or the RPC budget is zero, or if an excluded address is listed more
    /// than once.
    pub fn validate(&self) -> Result<()> {
        let positive = [
            ("shutdown_timeout", self.shutdown_timeout),
            ("worker.update_interval", self.worker.update_interval),
            ("server.request_timeout", self.server.request_timeout),
            ("blockchain.rpc_timeout", self.blockchain.rpc_timeout),
            (
                "blockchain.compute_units_per_second",
                self.blockchain.compute_units_per_second,
            ),
        ];
        for (name, value) in positive {
            ensure!(value > 0, "{name} must be greater than zero");
        }
        ensure!(
            self.server.max_concurrent_requests > 0,
            "server.max_concurrent_requests must be greater than zero"
        );

        self.excluded_sources()?;

        Ok(())
    }

    /// Returns the excluded sources as the domain type.
    ///
    /// # Errors
    ///
    /// Returns an error if an excluded address is listed more than once.
    pub fn excluded_sources(&self) -> Result<ExcludedSources> {
        let sources = self
            .excluded_sources
            .iter()
            .cloned()
            .map(Source::from)
            .collect();

        ExcludedSources::new(sources).context("Invalid excluded_sources")
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;

    fn repository_configuration() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../configuration")
    }

    /// Loads the repository's own configuration for `environment`.
    fn load(environment: Environment) -> Result<Config> {
        Config::load_from(&repository_configuration(), environment)
    }

    #[test]
    fn the_local_environment_loads_and_validates() {
        let config = load(Environment::Local).unwrap();

        assert_eq!(config.excluded_sources.len(), 1);
    }

    /// Loads the repository's `base.toml` under a production file that holds
    /// `overrides`, whatever `production.toml` itself says.
    fn load_production_with(overrides: &str) -> Result<Config> {
        let directory = std::env::temp_dir().join(format!("supply-config-{}", std::process::id()));
        std::fs::create_dir_all(&directory).unwrap();
        std::fs::copy(
            repository_configuration().join("base.toml"),
            directory.join("base.toml"),
        )
        .unwrap();
        std::fs::write(directory.join("production.toml"), overrides).unwrap();

        let config = Config::load_from(&directory, Environment::Production);
        std::fs::remove_dir_all(&directory).unwrap();
        config
    }

    // Falling back to the Anvil sink would publish a real token's total supply
    // as its circulating supply.
    #[test]
    fn an_environment_must_set_its_own_excluded_sources() {
        let error = load_production_with("").unwrap_err();
        assert!(
            format!("{error:#}").contains("excluded_sources"),
            "{error:#}"
        );

        let config = load_production_with("excluded_sources = []").unwrap();
        assert!(config.excluded_sources.is_empty());
        assert_eq!(config.worker.update_interval, 1200, "inherited from base");
    }

    /// A setting's name, and a change that sets it to a value that cannot work.
    type Break = (&'static str, fn(&mut Config));

    #[test]
    fn rejects_settings_that_cannot_work() {
        let breaks: [Break; 6] = [
            ("shutdown_timeout", |c| c.shutdown_timeout = 0),
            ("worker.update_interval", |c| c.worker.update_interval = 0),
            ("server.request_timeout", |c| c.server.request_timeout = 0),
            ("server.max_concurrent_requests", |c| {
                c.server.max_concurrent_requests = 0;
            }),
            ("blockchain.rpc_timeout", |c| c.blockchain.rpc_timeout = 0),
            ("blockchain.compute_units_per_second", |c| {
                c.blockchain.compute_units_per_second = 0;
            }),
        ];

        for (name, break_it) in breaks {
            let mut config = load(Environment::Local).unwrap();
            break_it(&mut config);

            let error = config.validate().expect_err(name).to_string();

            assert!(error.contains(name), "{name}: {error}");
        }
    }

    #[test]
    fn an_environment_file_overrides_the_base() {
        let local = load(Environment::Local).unwrap();

        assert_eq!(local.worker.update_interval, 60, "1200 in base");
        assert_eq!(local.server.port, 3000, "inherited from base");
    }
}
