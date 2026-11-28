use std::sync::Arc;
use std::time::Duration;

use anyhow::{Context, Result, bail};
use supply_core::service::TokenSupplyTracker;
use tracing::{error, info, warn};

use super::config::Config;
use super::environment::Environment;
use super::shutdown::{finish_within, shutdown_on_signal};
use super::telemetry::{install_metrics, setup_tracing};
use crate::adapter::inbound::admin::AdminServer;
use crate::adapter::inbound::http::{
    HTTP_REQUEST_DURATION_BUCKETS, HTTP_REQUEST_DURATION_SECONDS, HttpServer,
};
use crate::adapter::inbound::worker::{
    SUPPLY_REFRESH_DURATION_BUCKETS, SUPPLY_REFRESH_DURATION_SECONDS, TokenSupplyWorker,
};
use crate::adapter::outbound::blockchain::{
    self, BlockchainTokenMetadataProvider, BlockchainTokenSupplyProvider,
};
use crate::adapter::outbound::persistence::InMemoryTokenSupplyRepository;

/// Loads the configuration, wires the application, and runs it until Ctrl+C or
/// SIGTERM, then shuts the HTTP server and the worker down gracefully.
///
/// # Errors
///
/// Returns an error if the configuration cannot be loaded or is invalid, the
/// RPC URL is invalid or on the wrong chain, the token metadata cannot be
/// fetched, the HTTP server fails, or shutdown takes longer than
/// `shutdown_timeout`.
pub async fn run() -> Result<()> {
    let environment = Environment::from_env()?;
    let config = Config::load(environment)?;

    setup_tracing(std::io::stdout);
    let metrics = install_metrics(&[
        (HTTP_REQUEST_DURATION_SECONDS, HTTP_REQUEST_DURATION_BUCKETS),
        (
            SUPPLY_REFRESH_DURATION_SECONDS,
            SUPPLY_REFRESH_DURATION_BUCKETS,
        ),
    ])
    .context("Failed to install the metrics recorder")?;
    info!("Loaded configuration for {}", environment.as_str());

    let client = blockchain::connect(&config.blockchain)
        .await
        .context("Failed to connect to the blockchain RPC")?;

    let service = Arc::new(
        TokenSupplyTracker::load(
            &BlockchainTokenMetadataProvider::new(client.clone()),
            config.token,
            BlockchainTokenSupplyProvider::new(client),
            InMemoryTokenSupplyRepository::new(),
            config.excluded_sources()?,
        )
        .await
        .context("Failed to fetch the token metadata")?,
    );

    let shutdown = shutdown_on_signal();

    let worker = TokenSupplyWorker::new(service.clone(), &config.worker).spawn(shutdown.clone());

    let app = HttpServer::build(&config.server, service).await?;
    let admin = AdminServer::build(&config.admin, metrics).await?;

    // Both servers stop on the shared token. If either fails, cancel the token
    // so the other server and the worker stop too.
    let everything = async {
        let (served, admin_served) = tokio::join!(
            async {
                let result = app.run(shutdown.clone()).await;
                shutdown.cancel();
                result
            },
            async {
                let result = admin.run(shutdown.clone()).await;
                shutdown.cancel();
                result
            },
        );

        if let Err(e) = worker.await {
            error!(error = %e, "Supply worker panicked");
        }

        (served, admin_served)
    };

    let deadline = Duration::from_secs(config.shutdown_timeout);
    let Some((served, admin_served)) = finish_within(everything, &shutdown, deadline).await else {
        warn!(
            deadline_secs = deadline.as_secs(),
            "Shutdown did not finish in time, exiting anyway"
        );
        bail!(
            "shutdown did not finish within {} seconds",
            deadline.as_secs()
        );
    };

    served?;
    admin_served?;
    info!("Shutdown complete");

    Ok(())
}
