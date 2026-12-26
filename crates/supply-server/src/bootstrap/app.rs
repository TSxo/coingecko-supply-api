use std::sync::Arc;
use std::time::Duration;

use anyhow::{Context, Result, bail};
use axum::Router;
use supply_core::service::TokenSupplyTracker;
use supply_evm::{BlockchainTokenMetadataProvider, BlockchainTokenSupplyProvider};
use supply_http::{HTTP_REQUEST_DURATION_BUCKETS, HTTP_REQUEST_DURATION_SECONDS};
use tracing::{error, info, warn};

use super::config::Config;
use super::environment::Environment;
use super::shutdown::{finish_within, shutdown_on_signal};
use super::telemetry::{install_metrics, setup_tracing, spawn_metrics_upkeep};
use crate::adapter::inbound::admin;
use crate::adapter::inbound::listener::Listener;
use crate::adapter::inbound::worker::{
    SUPPLY_REFRESH_DURATION_BUCKETS, SUPPLY_REFRESH_DURATION_SECONDS, TokenSupplyWorker,
};
use crate::adapter::outbound::persistence::InMemoryTokenSupplyRepository;

/// Loads the configuration, wires the application, and runs it until Ctrl+C or
/// SIGTERM, then shuts both servers and the background tasks down gracefully.
///
/// # Errors
///
/// Returns an error if the configuration cannot be loaded or is invalid, the
/// RPC URL is invalid or on the wrong chain, the token metadata cannot be
/// fetched, either server fails, or shutdown takes longer than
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

    let client = supply_evm::connect(&config.blockchain)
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
    let exporter = metrics.clone();
    let upkeep = spawn_metrics_upkeep(move || exporter.run_upkeep(), shutdown.clone());

    let http = Listener::bind("http", &config.server.host, config.server.port)
        .await
        .context("Failed to bind the HTTP listener")?;

    let admin = Listener::bind("admin", &config.admin.host, config.admin.port)
        .await
        .context("Failed to bind the admin listener")?;

    // Both servers stop on the shared token. If either fails, cancel the token
    // so the other server and the background tasks stop too.
    let serve = async |listener: Listener, router: Router| {
        let result = listener.serve(router, shutdown.clone()).await;
        shutdown.cancel();
        result
    };

    let everything = async {
        let (served, admin_served) = tokio::join!(
            serve(http, supply_http::router(service, &config.server)),
            serve(admin, admin::router(metrics)),
        );

        if let Err(e) = worker.await {
            error!(error = %e, "Supply worker panicked");
        }

        if let Err(e) = upkeep.await {
            error!(error = %e, "Metrics upkeep panicked");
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
