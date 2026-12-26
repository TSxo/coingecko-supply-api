use std::sync::Arc;

use axum::Router;
use axum::body::Body;
use axum::http::{HeaderValue, Response, header};
use axum::routing::get;
use supply_core::port::inbound::QuerySupply;
use tower_http::set_header::SetResponseHeaderLayer;

use super::config::ServerConfig;
use super::middleware;
use super::openapi::openapi_json;
use super::route::{circulating_supply, livez, readyz, total_supply};

/// The `Cache-Control` value for successful supply responses.
pub const SUPPLY_CACHE_CONTROL: &str = "public, max-age=60";

/// Builds the application router, with every route and the middleware stack.
///
/// The router is independent of any socket, so tests can drive it in-process
/// with `tower::ServiceExt::oneshot`.
pub fn router<T>(service: Arc<T>, config: &ServerConfig) -> Router
where
    T: QuerySupply + 'static,
{
    // Successful supply responses may be cached briefly: the value changes
    // once per refresh. Errors are never cached.
    let supply = Router::new()
        .route("/v1/total", get(total_supply::<T>))
        .route("/v1/circulating", get(circulating_supply::<T>))
        .layer(SetResponseHeaderLayer::if_not_present(
            header::CACHE_CONTROL,
            |response: &Response<Body>| {
                response
                    .status()
                    .is_success()
                    .then(|| HeaderValue::from_static(SUPPLY_CACHE_CONTROL))
            },
        ));

    let routes = Router::new()
        .merge(supply)
        .route("/openapi.json", get(openapi_json))
        .route("/livez", get(livez))
        .route("/readyz", get(readyz::<T>))
        .with_state(service);

    middleware::apply(routes, config)
}
