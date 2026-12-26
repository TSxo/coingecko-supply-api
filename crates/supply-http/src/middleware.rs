//! The middleware stack around every route.

use std::any::Any;
use std::time::{Duration, Instant};

use axum::body::Body;
use axum::error_handling::HandleErrorLayer;
use axum::extract::MatchedPath;
use axum::http::{HeaderName, Method, Request, Response, StatusCode};
use axum::middleware::{self, Next};
use axum::response::IntoResponse;
use axum::{BoxError, Json, Router};
use tower::ServiceBuilder;
use tower::limit::GlobalConcurrencyLimitLayer;
use tower::load_shed::LoadShedLayer;
use tower_http::catch_panic::CatchPanicLayer;
use tower_http::request_id::{MakeRequestUuid, PropagateRequestIdLayer, SetRequestIdLayer};
use tower_http::timeout::TimeoutLayer;
use tower_http::trace::TraceLayer;
use tracing::{Span, error, field, info, info_span};

use super::config::ServerConfig;
use super::dto::ErrorBody;

/// The header that carries the request ID, in both directions.
pub const REQUEST_ID_HEADER: HeaderName = HeaderName::from_static("x-request-id");

/// Wraps `router` in the middleware stack, with the limits in `config`.
pub fn apply<S>(router: Router<S>, config: &ServerConfig) -> Router<S>
where
    S: Clone + Send + Sync + 'static,
{
    let trace = TraceLayer::new_for_http()
        .make_span_with(make_span)
        .on_request(())
        .on_response(on_response);

    router.layer(
        ServiceBuilder::new()
            .layer(SetRequestIdLayer::new(REQUEST_ID_HEADER, MakeRequestUuid))
            .layer(trace)
            .layer(PropagateRequestIdLayer::new(REQUEST_ID_HEADER))
            .layer(middleware::from_fn(record_metrics))
            .layer(HandleErrorLayer::new(handle_overload))
            .layer(LoadShedLayer::new())
            // Global: axum builds route layers once per route, so a plain
            // `ConcurrencyLimitLayer` would give each route its own limit.
            .layer(GlobalConcurrencyLimitLayer::new(
                config.max_concurrent_requests,
            ))
            .layer(CatchPanicLayer::custom(handle_panic))
            .layer(TimeoutLayer::with_status_code(
                StatusCode::SERVICE_UNAVAILABLE,
                Duration::from_secs(config.request_timeout),
            )),
    )
}

/// The request counter, labelled by method, route, and status.
pub const HTTP_REQUESTS_TOTAL: &str = "http_requests_total";

/// The request latency histogram, in seconds, labelled by method, route, and
/// status.
pub const HTTP_REQUEST_DURATION_SECONDS: &str = "http_request_duration_seconds";

/// The bucket bounds of [`HTTP_REQUEST_DURATION_SECONDS`], in seconds: fine
/// below 100 ms, where a healthy read from memory lands, up to the timeout.
pub const HTTP_REQUEST_DURATION_BUCKETS: &[f64] = &[
    0.001, 0.005, 0.01, 0.025, 0.05, 0.1, 0.25, 0.5, 1.0, 2.5, 5.0, 10.0,
];

/// The `route` label for requests that matched no route. Using one value keeps
/// the label's cardinality bounded, however many paths are probed.
const UNMATCHED_ROUTE: &str = "unmatched";

/// The `method` label for `method`. HTTP allows any token as a method, so the
/// ones outside the standard share a value, or a caller could add a series with
/// every request.
const fn method_label(method: &Method) -> &'static str {
    match *method {
        Method::GET => "GET",
        Method::HEAD => "HEAD",
        Method::POST => "POST",
        Method::PUT => "PUT",
        Method::PATCH => "PATCH",
        Method::DELETE => "DELETE",
        Method::OPTIONS => "OPTIONS",
        Method::TRACE => "TRACE",
        Method::CONNECT => "CONNECT",
        _ => "other",
    }
}

/// Records [`HTTP_REQUESTS_TOTAL`] and [`HTTP_REQUEST_DURATION_SECONDS`] for
/// one request.
async fn record_metrics(request: Request<Body>, next: Next) -> Response<Body> {
    let method = method_label(request.method());
    let route = request
        .extensions()
        .get::<MatchedPath>()
        .map_or(UNMATCHED_ROUTE, MatchedPath::as_str)
        .to_owned();

    let started = Instant::now();
    let response = next.run(request).await;
    let elapsed = started.elapsed().as_secs_f64();

    let labels = [
        ("method", method.to_owned()),
        ("route", route),
        ("status", response.status().as_u16().to_string()),
    ];

    metrics::counter!(HTTP_REQUESTS_TOTAL, &labels).increment(1);
    metrics::histogram!(HTTP_REQUEST_DURATION_SECONDS, &labels).record(elapsed);

    response
}

/// Opens the span for one request. `status` and `latency_ms` are recorded when
/// the response is ready.
fn make_span(request: &Request<Body>) -> Span {
    // The matched route, such as `/v1/total`, keeps cardinality bounded; an
    // unmatched request falls back to its path.
    let route = request
        .extensions()
        .get::<MatchedPath>()
        .map_or_else(|| request.uri().path(), MatchedPath::as_str);

    let request_id = request
        .headers()
        .get(&REQUEST_ID_HEADER)
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default();

    info_span!(
        "http_request",
        method = %request.method(),
        route = %route,
        request_id = %request_id,
        status = field::Empty,
        latency_ms = field::Empty,
    )
}

/// Records the outcome on the request span and logs one line per request.
fn on_response<B>(response: &Response<B>, latency: Duration, span: &Span) {
    span.record("status", response.status().as_u16());
    span.record("latency_ms", latency.as_millis());

    info!("Request finished");
}

/// Answers a shed request with a JSON `503`. Load shedding is the only error
/// the layers below can return.
async fn handle_overload(_: BoxError) -> (StatusCode, Json<ErrorBody>) {
    (
        StatusCode::SERVICE_UNAVAILABLE,
        Json(ErrorBody::new("the server is busy, try again shortly")),
    )
}

/// Turns a handler panic into a JSON `500` and logs the panic message.
#[expect(
    clippy::needless_pass_by_value,
    reason = "`CatchPanicLayer::custom` passes the panic payload by value"
)]
fn handle_panic(panic: Box<dyn Any + Send + 'static>) -> Response<Body> {
    let message = panic
        .downcast_ref::<&str>()
        .map(|s| (*s).to_owned())
        .or_else(|| panic.downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "unknown panic".to_owned());

    error!(panic = %message, "Handler panicked");

    (
        StatusCode::INTERNAL_SERVER_ERROR,
        Json(ErrorBody::new("internal server error")),
    )
        .into_response()
}
