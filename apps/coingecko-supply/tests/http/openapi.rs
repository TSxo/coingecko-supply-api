//! The OpenAPI document, and that `docs/openapi.json` matches it.

use std::path::PathBuf;

use axum::http::StatusCode;
use coingecko_supply::adapter::inbound::http::openapi::ApiDoc;
use utoipa::OpenApi;

use crate::common::{get, ready};

fn committed_spec() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../docs/openapi.json")
}

#[tokio::test]
async fn the_spec_is_served_and_lists_every_path() {
    let response = get(ready(), "/openapi.json").await;

    assert_eq!(response.status, StatusCode::OK);
    let spec = response.json();
    for path in ["/v1/total", "/v1/circulating", "/livez", "/readyz"] {
        assert!(spec["paths"][path].is_object(), "missing {path}");
    }
}

/// `docs/openapi.json` must match the code. Run with `UPDATE_OPENAPI=1`, or
/// `just openapi`, to rewrite it after changing the API.
#[test]
fn the_committed_spec_is_up_to_date() {
    let generated = ApiDoc::openapi().to_pretty_json().unwrap() + "\n";

    if std::env::var_os("UPDATE_OPENAPI").is_some() {
        std::fs::write(committed_spec(), &generated).unwrap();
        return;
    }

    let committed = std::fs::read_to_string(committed_spec()).unwrap_or_default();
    assert!(
        committed == generated,
        "docs/openapi.json is out of date; run `just openapi`"
    );
}
