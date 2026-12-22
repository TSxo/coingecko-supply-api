//! A bound TCP listener that serves an Axum router until shutdown. Both the
//! public API and the admin `/metrics` listener use it.

use axum::Router;
use tokio::net::TcpListener;
use tokio_util::sync::CancellationToken;
use tracing::info;

/// A bound socket, named for its logs.
pub struct Listener {
    name: &'static str,
    listener: TcpListener,
}

impl Listener {
    /// Binds `host:port`. Port `0` binds a free port, which tests use.
    ///
    /// # Errors
    ///
    /// Returns an I/O error if the address cannot be bound.
    pub async fn bind(name: &'static str, host: &str, port: u16) -> std::io::Result<Self> {
        let listener = TcpListener::bind((host, port)).await?;

        Ok(Self { name, listener })
    }

    /// Returns the bound port.
    ///
    /// # Errors
    ///
    /// Returns an I/O error if the local address cannot be read.
    pub fn port(&self) -> std::io::Result<u16> {
        Ok(self.listener.local_addr()?.port())
    }

    /// Serves `router` until `shutdown` is cancelled, then stops accepting
    /// connections and waits for in-flight requests to finish.
    ///
    /// # Errors
    ///
    /// Returns an I/O error if the server fails.
    pub async fn serve(self, router: Router, shutdown: CancellationToken) -> std::io::Result<()> {
        let name = self.name;
        info!(server = name, address = %self.listener.local_addr()?, "Listening");

        axum::serve(self.listener, router)
            .with_graceful_shutdown(shutdown.cancelled_owned())
            .await?;

        info!(server = name, "Stopped");
        Ok(())
    }
}
