use alloy::primitives::U256;
use axum::Json;
use axum::extract::State;
use supply_core::domain::TokenSupply;
use supply_core::port::inbound::TokenSupplyService;

use crate::adapter::inbound::http::dto::{ErrorBody, SupplyResponse};
use crate::adapter::inbound::http::error::ApiError;
use crate::adapter::inbound::http::state::AppState;

/// `GET /v1/total`: the current total supply as `{"result": "<amount>"}`.
///
/// Responds `503 Service Unavailable` until the first refresh has succeeded.
/// After that it serves the last good value, even if later refreshes fail;
/// `/readyz` reports when that value is stale.
///
/// # Errors
///
/// Returns an [`ApiError`] when no supply is available or it cannot be read
/// or formatted; the error becomes a JSON response with its status code.
#[utoipa::path(
    get,
    path = "/v1/total",
    tag = "supply",
    summary = "The current total supply",
    responses(
        (
            status = 200,
            description = "The total supply, in whole tokens with every decimal place",
            body = SupplyResponse,
            headers(
                ("cache-control" = String, description = "public, max-age=60"),
                ("x-request-id" = String, description = "The request ID"),
            ),
        ),
        (status = 503, description = "No supply has been recorded yet, or the server is busy", body = ErrorBody),
        (status = 500, description = "The supply could not be read or formatted", body = ErrorBody),
    ),
)]
pub async fn total_supply<T>(
    State(state): State<AppState<T>>,
) -> Result<Json<SupplyResponse>, ApiError>
where
    T: TokenSupplyService + 'static,
{
    respond(&state, TokenSupply::total).await
}

/// `GET /v1/circulating`: the current circulating supply as
/// `{"result": "<amount>"}`.
///
/// Responds `503 Service Unavailable` until the first refresh has succeeded.
/// After that it serves the last good value, even if later refreshes fail;
/// `/readyz` reports when that value is stale.
///
/// # Errors
///
/// Returns an [`ApiError`] when no supply is available or it cannot be read
/// or formatted; the error becomes a JSON response with its status code.
#[utoipa::path(
    get,
    path = "/v1/circulating",
    tag = "supply",
    summary = "The current circulating supply",
    responses(
        (
            status = 200,
            description = "The circulating supply, in whole tokens with every decimal place",
            body = SupplyResponse,
            headers(
                ("cache-control" = String, description = "public, max-age=60"),
                ("x-request-id" = String, description = "The request ID"),
            ),
        ),
        (status = 503, description = "No supply has been recorded yet, or the server is busy", body = ErrorBody),
        (status = 500, description = "The supply could not be read or formatted", body = ErrorBody),
    ),
)]
pub async fn circulating_supply<T>(
    State(state): State<AppState<T>>,
) -> Result<Json<SupplyResponse>, ApiError>
where
    T: TokenSupplyService + 'static,
{
    respond(&state, TokenSupply::circulating).await
}

/// Reads the current supply and formats the amount that `pick` selects.
async fn respond<T>(
    state: &AppState<T>,
    pick: fn(&TokenSupply) -> U256,
) -> Result<Json<SupplyResponse>, ApiError>
where
    T: TokenSupplyService + 'static,
{
    let supply = state.service.current().await?;

    Ok(Json(SupplyResponse::from_base_units(
        pick(&supply),
        supply.decimals(),
    )?))
}
