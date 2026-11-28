use std::sync::Arc;
use std::time::{Duration, Instant};

use supply_core::port::inbound::TokenSupplyService;
use tokio::task::JoinHandle;
use tokio::time::{MissedTickBehavior, interval};
use tokio_util::sync::CancellationToken;
use tracing::{error, info};

use super::config::WorkerConfig;
use super::metrics::record_refresh;

/// Refreshes the token supply on a timer.
///
/// The first refresh runs immediately, then one per `update_interval`.
pub struct TokenSupplyWorker<S> {
    token_supply_service: Arc<S>,
    update_interval: Duration,
}

impl<S> TokenSupplyWorker<S>
where
    S: TokenSupplyService + 'static,
{
    /// Creates a worker that refreshes `token_supply_service` at the interval
    /// in `config`.
    pub const fn new(token_supply_service: Arc<S>, config: &WorkerConfig) -> Self {
        Self {
            token_supply_service,
            update_interval: Duration::from_secs(config.update_interval),
        }
    }

    /// Spawns the worker and returns its task handle.
    ///
    /// The worker runs until `shutdown` is cancelled. A refresh in progress
    /// finishes first, so the stored supply is never left half-written.
    /// Awaiting the handle waits for the worker to stop, and surfaces a panic
    /// as an error instead of losing it.
    pub fn spawn(self, shutdown: CancellationToken) -> JoinHandle<()> {
        info!(
            interval_secs = self.update_interval.as_secs(),
            "Starting supply worker"
        );

        let mut ticker = interval(self.update_interval);

        // After a slow refresh, wait a full interval rather than catching up
        // with a burst of refreshes.
        ticker.set_missed_tick_behavior(MissedTickBehavior::Delay);

        tokio::spawn(async move {
            loop {
                tokio::select! {
                    // Prefer shutdown when both are ready.
                    biased;

                    () = shutdown.cancelled() => break,
                    _ = ticker.tick() => {
                        let started = Instant::now();
                        let result = self.token_supply_service.refresh().await;
                        record_refresh(&result, started.elapsed());

                        match result {
                            Ok(supply) => info!(
                                block = supply.block_number(),
                                "Refreshed token supply"
                            ),
                            Err(e) => error!(error = %e, "Failed to refresh token supply"),
                        }
                    }
                }
            }

            info!("Supply worker stopped");
        })
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicU32, Ordering};

    use alloy::primitives::U256;
    use supply_core::domain::{SupplyError, TokenSupply};

    use super::*;

    /// Counts refreshes, which all succeed or all fail.
    struct MockTokenSupplyService {
        refreshes: AtomicU32,
        fails: bool,
    }

    impl MockTokenSupplyService {
        fn succeeding() -> Arc<Self> {
            Self::with_outcome(false)
        }

        fn failing() -> Arc<Self> {
            Self::with_outcome(true)
        }

        fn with_outcome(fails: bool) -> Arc<Self> {
            Arc::new(Self {
                refreshes: AtomicU32::new(0),
                fails,
            })
        }

        fn refreshes(&self) -> u32 {
            self.refreshes.load(Ordering::SeqCst)
        }
    }

    #[expect(clippy::unused_async_trait_impl, reason = "a mock: nothing to await")]
    impl TokenSupplyService for MockTokenSupplyService {
        async fn refresh(&self) -> Result<TokenSupply, SupplyError> {
            self.refreshes.fetch_add(1, Ordering::SeqCst);

            if self.fails {
                Err(SupplyError::InvalidData("simulated refresh failure".into()))
            } else {
                Ok(supply())
            }
        }

        async fn current(&self) -> Result<TokenSupply, SupplyError> {
            Ok(supply())
        }
    }

    fn supply() -> TokenSupply {
        TokenSupply::new(
            U256::from(2_000),
            U256::from(1_000),
            18,
            1,
            std::time::SystemTime::UNIX_EPOCH,
        )
        .unwrap()
    }

    fn worker(service: Arc<MockTokenSupplyService>) -> TokenSupplyWorker<MockTokenSupplyService> {
        TokenSupplyWorker::new(
            service,
            &WorkerConfig {
                update_interval: 60,
            },
        )
    }

    /// Lets the spawned worker run until it next waits on its timer.
    async fn settle() {
        for _ in 0..10 {
            tokio::task::yield_now().await;
        }
    }

    // Time is paused, so `advance` moves the worker's clock instantly and the
    // counts are exact.

    #[tokio::test(start_paused = true)]
    async fn worker_refreshes_immediately_then_on_each_interval() {
        let service = MockTokenSupplyService::succeeding();
        let shutdown = CancellationToken::new();
        let handle = worker(service.clone()).spawn(shutdown.clone());

        settle().await;
        assert_eq!(service.refreshes(), 1, "refreshes on start");

        tokio::time::advance(Duration::from_secs(60)).await;
        settle().await;
        assert_eq!(service.refreshes(), 2, "refreshes after one interval");

        tokio::time::advance(Duration::from_secs(59)).await;
        settle().await;
        assert_eq!(service.refreshes(), 2, "waits for the full interval");

        shutdown.cancel();
        handle.await.unwrap();
    }

    #[tokio::test(start_paused = true)]
    async fn worker_keeps_refreshing_after_errors() {
        let service = MockTokenSupplyService::failing();
        let shutdown = CancellationToken::new();
        let handle = worker(service.clone()).spawn(shutdown.clone());

        for _ in 0..3 {
            settle().await;
            tokio::time::advance(Duration::from_secs(60)).await;
        }
        settle().await;

        assert_eq!(service.refreshes(), 4);

        shutdown.cancel();
        handle.await.unwrap();
    }

    #[tokio::test(start_paused = true)]
    async fn worker_stops_on_shutdown() {
        let service = MockTokenSupplyService::succeeding();
        let shutdown = CancellationToken::new();
        let handle = worker(service.clone()).spawn(shutdown.clone());
        settle().await;

        shutdown.cancel();
        handle.await.expect("worker should stop cleanly");

        tokio::time::advance(Duration::from_secs(600)).await;
        settle().await;
        assert_eq!(service.refreshes(), 1, "no refreshes after shutdown");
    }
}
