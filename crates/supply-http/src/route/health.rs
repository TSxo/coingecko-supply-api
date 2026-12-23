use axum::extract::State;
use axum::http::StatusCode;
use supply_core::port::inbound::QuerySupply;
use tracing::warn;

use crate::state::AppState;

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
/// Returns `200 OK`, with an empty body, once a supply has been recorded, even
/// if later refreshes fail, because the supply endpoints keep serving the last
/// good value. It returns `503 Service Unavailable` before the first successful
/// refresh, or when the supply cannot be read. A stale supply is for alerting,
/// not readiness: failing it would take every instance out of rotation at once.
#[utoipa::path(
    get,
    path = "/readyz",
    tag = "health",
    summary = "Readiness",
    responses(
        (status = 200, description = "A supply has been recorded"),
        (status = 503, description = "No supply yet, or it cannot be read"),
    ),
)]
pub async fn readyz<T>(State(state): State<AppState<T>>) -> StatusCode
where
    T: QuerySupply + 'static,
{
    match state.service.current().await {
        Ok(_) => StatusCode::OK,
        Err(e) => {
            warn!(error = %e, "Not ready");
            StatusCode::SERVICE_UNAVAILABLE
        }
    }
}
