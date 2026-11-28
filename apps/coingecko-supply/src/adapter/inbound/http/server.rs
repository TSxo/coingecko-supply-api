use std::sync::Arc;

use axum::Router;
use supply_core::port::inbound::TokenSupplyService;
use tokio::net::TcpListener;
use tokio_util::sync::CancellationToken;
use tracing::info;

use super::config::ServerConfig;
use super::router::router;

/// The HTTP server: a bound listener and the application router.
pub struct HttpServer {
    listener: TcpListener,
    router: Router,
}

impl HttpServer {
    /// Binds the address in `config` and builds the router around `service`.
    ///
    /// # Errors
    ///
    /// Returns an I/O error if the address cannot be bound.
    pub async fn build<T>(config: &ServerConfig, service: Arc<T>) -> std::io::Result<Self>
    where
        T: TokenSupplyService + 'static,
    {
        let listener = TcpListener::bind((config.host.as_str(), config.port)).await?;

        Ok(Self {
            listener,
            router: router(service, config),
        })
    }

    /// Returns the bound port.
    ///
    /// # Errors
    ///
    /// Returns an I/O error if the local address cannot be read.
    pub fn port(&self) -> std::io::Result<u16> {
        Ok(self.listener.local_addr()?.port())
    }

    /// Serves requests until `shutdown` is cancelled, then stops accepting
    /// connections and waits for in-flight requests to finish.
    ///
    /// # Errors
    ///
    /// Returns an I/O error if the server fails.
    pub async fn run(self, shutdown: CancellationToken) -> std::io::Result<()> {
        info!(address = %self.listener.local_addr()?, "HTTP server listening");

        axum::serve(self.listener, self.router)
            .with_graceful_shutdown(shutdown.cancelled_owned())
            .await?;

        info!("HTTP server stopped");
        Ok(())
    }
}
