//! The OpenAPI description of the public API, served at `/openapi.json` and
//! committed as `docs/openapi.json`.

use axum::Json;
use utoipa::OpenApi;

use super::dto::{ErrorBody, SupplyResponse};
use super::route::{health, supply};

/// The OpenAPI document, built from the handlers' `#[utoipa::path]` attributes.
#[derive(OpenApi)]
#[openapi(
    info(
        title = "CoinGecko Supply API",
        description = "An ERC-20 token's total and circulating supply, in the format CoinGecko asks for.",
        license(name = "MIT"),
    ),
    paths(
        supply::total_supply,
        supply::circulating_supply,
        health::livez,
        health::readyz,
    ),
    components(schemas(SupplyResponse, ErrorBody)),
    tags(
        (name = "supply", description = "Token supply, for CoinGecko"),
        (name = "health", description = "Probes for orchestrators"),
    ),
)]
pub struct ApiDoc;

/// `GET /openapi.json`: the OpenAPI document.
pub async fn openapi_json() -> Json<utoipa::openapi::OpenApi> {
    Json(ApiDoc::openapi())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::adapter::inbound::http::router::SUPPLY_CACHE_CONTROL;

    // utoipa needs a string literal for header descriptions, so the documented
    // value is written out in each handler; this keeps it equal to the header.
    #[test]
    fn the_documented_cache_control_matches_the_header_sent() {
        let spec = serde_json::to_value(ApiDoc::openapi()).unwrap();

        for path in ["/v1/total", "/v1/circulating"] {
            let documented = &spec["paths"][path]["get"]["responses"]["200"]["headers"]["cache-control"]
                ["description"];

            assert_eq!(documented.as_str(), Some(SUPPLY_CACHE_CONTROL), "{path}");
        }
    }
}
