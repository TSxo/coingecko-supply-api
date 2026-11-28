use std::time::SystemTime;

use axum::extract::State;
use axum::http::StatusCode;
use supply_core::port::inbound::TokenSupplyService;
use tracing::warn;

use crate::adapter::inbound::http::state::AppState;

/// `GET /livez`: liveness. Returns `200 OK` while the process can answer
/// requests, so an orchestrator restarts it only when it is truly stuck.
#[utoipa::path(
    get,
    path = "/livez",
    tag = "health",
    summary = "Liveness",
    responses((status = 200, description = "The process is serving requests")),
)]
pub async fn livez() -> StatusCode {
    StatusCode::OK
}

/// `GET /readyz`: readiness.
///
/// Returns `200 OK`, with an empty body, when a supply has been recorded and is
/// younger than `stale_after`. Otherwise it returns `503 Service Unavailable`:
/// before the first successful refresh, when refreshes have been failing for
/// longer than `stale_after`, or when the supply cannot be read.
#[utoipa::path(
    get,
    path = "/readyz",
    tag = "health",
    summary = "Readiness",
    responses(
        (status = 200, description = "A supply has been recorded and is fresh"),
        (status = 503, description = "No supply yet, the supply is stale, or it cannot be read"),
    ),
)]
pub async fn readyz<T>(State(state): State<AppState<T>>) -> StatusCode
where
    T: TokenSupplyService + 'static,
{
    let supply = match state.service.current().await {
        Ok(supply) => supply,
        Err(e) => {
            warn!(error = %e, "Not ready");
            return StatusCode::SERVICE_UNAVAILABLE;
        }
    };

    let now = SystemTime::now();

    if supply.is_stale(state.stale_after, now) {
        warn!(
            block = supply.block_number(),
            age_secs = supply.age(now).as_secs(),
            "Not ready: the stored supply is stale"
        );

        return StatusCode::SERVICE_UNAVAILABLE;
    }

    StatusCode::OK
}
