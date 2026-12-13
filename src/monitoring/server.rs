//! HTTP server for the monitoring web view (issue #14).
//!
//! Serves a small JSON API plus the embedded React frontend:
//!
//! - `GET /api/v1/health` — liveness probe with per-feed connectivity/staleness
//! - `GET /api/v1/metrics` — Prometheus text metrics (refreshes, prices, feeds)
//! - `GET /api/v1/prices` — latest exchange prices
//! - `GET /api/v1/history` — exchange price time series per symbol
//! - `GET /api/v1/predictions` — prediction snapshot history per symbol
//! - `GET /api/v1/bands` — derived likelihood bands (chart stripes)
//! - `GET /api/v1/band-history` — likelihood band history per symbol
//! - `GET /api/v1/ranges` — price-range distributions (R4 overlays)
//! - `GET /api/v1/orders` — the bot's planned orders
//! - `GET /api/v1/decisions` — strategy decision log (REQ-023)
//! - `GET /api/v1/venues` — prediction venues behind the feeds (REQ-018)
//! - `GET /api/v1/venue-history` — venue-provided time+price history (REQ-013)
//! - `GET /api/v1/trading` — wallet, positions and placed orders (R6)
//! - `GET /api/v1/overview` — everything above in one payload
//! - `GET /`, `/app.js`, `/streams.js`, `/cache.js`, `/styles.css`,
//!   `/favicon.svg` — the web view itself
//!
//! CORS is off by default (same-origin only) and enabled with `--monitor-cors`.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::sync::Arc;

use axum::extract::State;
use axum::http::header;
use axum::response::{Html, IntoResponse};
use axum::routing::get;
use axum::Json;
use axum::Router;
use chrono::{DateTime, Utc};
use serde::Serialize;
use tower_http::cors::CorsLayer;

use super::state::{
    BandHistoryEntry, DecisionSnapshot, FeedHealth, MonitoringState, OrderSnapshot,
    PositionSnapshot, PricePoint, WalletSnapshot,
};
use crate::domain::PlannedOrders;
use crate::prediction::{LikelihoodBand, PredictionSnapshot, RangeDistribution, VenuePricePoint};

/// Embedded frontend assets (no build step required).
const INDEX_HTML: &str = include_str!("../../web/index.html");
const APP_JS: &str = include_str!("../../web/app.js");
const STREAMS_JS: &str = include_str!("../../web/streams.js");
const CACHE_JS: &str = include_str!("../../web/cache.js");
const STYLES_CSS: &str = include_str!("../../web/styles.css");
const DEMO_OVERVIEW_JSON: &str = include_str!("../../web/data/overview.json");

/// Inline SVG favicon (blue stripe motif) served at /favicon.svg.
const FAVICON_SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16"><rect width="16" height="16" rx="3" fill="#0d1117"/><rect x="2" y="4" width="12" height="2" rx="1" fill="#2962ff" opacity="0.85"/><rect x="2" y="7" width="12" height="2" rx="1" fill="#2962ff" opacity="0.5"/><rect x="2" y="10" width="12" height="2" rx="1" fill="#2962ff" opacity="0.25"/></svg>"##;

/// Liveness probe response with per-feed connectivity and staleness.
#[derive(Debug, Serialize)]
struct HealthResponse {
    /// `"ok"` when every known feed is up, `"degraded"` otherwise.
    status: &'static str,
    /// Crate version.
    version: &'static str,
    /// Completed refresh cycles.
    refresh_count: u64,
    /// When the state was last refreshed.
    updated_at: Option<DateTime<Utc>>,
    /// Per-feed connectivity and staleness (sorted for stable output).
    feeds: BTreeMap<String, FeedHealth>,
}

/// Aggregated payload served at `/api/v1/overview`.
///
/// Also used by the demo generator so the static demo payload and the live
/// API payload always share the exact same shape.
#[derive(Debug, Serialize)]
pub struct OverviewResponse {
    /// Latest exchange prices.
    prices: Vec<PricePoint>,
    /// Exchange price time series per symbol (sorted keys for stable output).
    history: BTreeMap<String, Vec<PricePoint>>,
    /// Prediction snapshot history per symbol.
    predictions: BTreeMap<String, Vec<PredictionSnapshot>>,
    /// Latest likelihood bands per symbol.
    bands: BTreeMap<String, Vec<LikelihoodBand>>,
    /// Likelihood band history per symbol (chart stripes).
    band_history: BTreeMap<String, Vec<BandHistoryEntry>>,
    /// Price-range distributions per symbol (R4 min/max overlays).
    ranges: BTreeMap<String, RangeDistribution>,
    /// Planned orders.
    orders: PlannedOrders,
    /// Wallet snapshot (R6).
    wallet: Option<WalletSnapshot>,
    /// Position snapshots (R6).
    positions: Vec<PositionSnapshot>,
    /// Orders the bot actually placed, with status and fills (R6).
    trades: Vec<OrderSnapshot>,
    /// Prediction venues behind the data feeds (REQ-018).
    venues: Vec<String>,
    /// Venue-provided time+price history per symbol (REQ-013).
    venue_history: BTreeMap<String, Vec<VenuePricePoint>>,
    /// Strategy decision log (REQ-023).
    decisions: Vec<DecisionSnapshot>,
    /// When the state was last refreshed.
    updated_at: Option<DateTime<Utc>>,
}

impl OverviewResponse {
    /// Builds the aggregated payload from the shared monitoring state.
    pub(crate) async fn from_state(state: &MonitoringState) -> Self {
        Self {
            prices: state.prices().await,
            history: state.all_price_history().await.into_iter().collect(),
            predictions: state.predictions().await.into_iter().collect(),
            bands: state.bands().await.into_iter().collect(),
            band_history: state.band_history().await.into_iter().collect(),
            ranges: state.ranges().await.into_iter().collect(),
            orders: state.orders().await,
            wallet: state.wallet().await,
            positions: state.positions().await,
            trades: state.trades().await,
            venues: state.venues().await,
            venue_history: state.venue_history().await.into_iter().collect(),
            decisions: state.decisions().await,
            updated_at: state.updated_at().await,
        }
    }
}

/// Health probe: `GET /api/v1/health`.
async fn health(State(state): State<Arc<MonitoringState>>) -> impl IntoResponse {
    let feeds: BTreeMap<String, FeedHealth> = state.feed_health().await.into_iter().collect();
    let degraded = feeds.values().any(|feed| !feed.up);
    Json(HealthResponse {
        status: if degraded { "degraded" } else { "ok" },
        version: crate::VERSION,
        refresh_count: state.refresh_count().await,
        updated_at: state.updated_at().await,
        feeds,
    })
}

/// Prometheus metrics: `GET /api/v1/metrics`.
async fn metrics(State(state): State<Arc<MonitoringState>>) -> impl IntoResponse {
    (
        [(
            header::CONTENT_TYPE,
            "text/plain; version=0.0.4; charset=utf-8",
        )],
        render_metrics(&state).await,
    )
}

/// Renders the monitoring state as Prometheus text exposition format.
///
/// Series are emitted in sorted order so repeated scrapes are stable.
async fn render_metrics(state: &MonitoringState) -> String {
    let mut out = String::new();

    out.push_str("# HELP trader_bot_refresh_total Completed monitoring refresh cycles.\n");
    out.push_str("# TYPE trader_bot_refresh_total counter\n");
    writeln!(
        out,
        "trader_bot_refresh_total {}",
        state.refresh_count().await
    )
    .expect("writing to a String cannot fail");

    if let Some(updated) = state.updated_at().await {
        out.push_str("# HELP trader_bot_last_refresh_timestamp_ms Unix milliseconds of the last completed refresh.\n");
        out.push_str("# TYPE trader_bot_last_refresh_timestamp_ms gauge\n");
        writeln!(
            out,
            "trader_bot_last_refresh_timestamp_ms {}",
            updated.timestamp_millis()
        )
        .expect("writing to a String cannot fail");
    }

    out.push_str("# HELP trader_bot_price_last Last exchange price per symbol.\n");
    out.push_str("# TYPE trader_bot_price_last gauge\n");
    for price in state.prices().await {
        writeln!(
            out,
            "trader_bot_price_last{{symbol=\"{}\"}} {}",
            price.symbol,
            price.last_price.amount()
        )
        .expect("writing to a String cannot fail");
    }

    out.push_str("# HELP trader_bot_band_probability Likelihood band probability per symbol and price range.\n");
    out.push_str("# TYPE trader_bot_band_probability gauge\n");
    let bands = state.bands().await;
    let mut symbols: Vec<&String> = bands.keys().collect();
    symbols.sort();
    for symbol in symbols {
        for band in &bands[symbol] {
            writeln!(
                out,
                "trader_bot_band_probability{{symbol=\"{}\",low=\"{:.2}\",high=\"{:.2}\"}} {:.6}",
                symbol, band.low, band.high, band.probability
            )
            .expect("writing to a String cannot fail");
        }
    }

    out.push_str("# HELP trader_bot_feed_up Whether the data feed is up (1) or down (0).\n");
    out.push_str("# TYPE trader_bot_feed_up gauge\n");
    out.push_str("# HELP trader_bot_feed_updates_total Successful updates per feed.\n");
    out.push_str("# TYPE trader_bot_feed_updates_total counter\n");
    out.push_str("# HELP trader_bot_feed_failures_total Failed attempts per feed.\n");
    out.push_str("# TYPE trader_bot_feed_failures_total counter\n");
    out.push_str("# HELP trader_bot_feed_last_success_timestamp_ms Unix milliseconds of the last successful feed update.\n");
    out.push_str("# TYPE trader_bot_feed_last_success_timestamp_ms gauge\n");
    let health = state.feed_health().await;
    let mut feeds: Vec<&String> = health.keys().collect();
    feeds.sort();
    for feed in feeds {
        let entry = &health[feed];
        writeln!(
            out,
            "trader_bot_feed_up{{feed=\"{}\"}} {}",
            feed,
            u8::from(entry.up)
        )
        .expect("writing to a String cannot fail");
        writeln!(
            out,
            "trader_bot_feed_updates_total{{feed=\"{}\"}} {}",
            feed, entry.updates
        )
        .expect("writing to a String cannot fail");
        writeln!(
            out,
            "trader_bot_feed_failures_total{{feed=\"{}\"}} {}",
            feed, entry.failures
        )
        .expect("writing to a String cannot fail");
        if let Some(last_success) = entry.last_success {
            writeln!(
                out,
                "trader_bot_feed_last_success_timestamp_ms{{feed=\"{}\"}} {}",
                feed,
                last_success.timestamp_millis()
            )
            .expect("writing to a String cannot fail");
        }
    }

    out
}

/// Latest prices: `GET /api/v1/prices`.
async fn prices(State(state): State<Arc<MonitoringState>>) -> impl IntoResponse {
    Json(state.prices().await)
}

/// Price time series: `GET /api/v1/history`.
async fn history(State(state): State<Arc<MonitoringState>>) -> impl IntoResponse {
    Json(
        state
            .all_price_history()
            .await
            .into_iter()
            .collect::<BTreeMap<_, _>>(),
    )
}

/// Prediction history: `GET /api/v1/predictions`.
async fn predictions(State(state): State<Arc<MonitoringState>>) -> impl IntoResponse {
    Json(
        state
            .predictions()
            .await
            .into_iter()
            .collect::<BTreeMap<_, _>>(),
    )
}

/// Latest likelihood bands: `GET /api/v1/bands`.
async fn bands(State(state): State<Arc<MonitoringState>>) -> impl IntoResponse {
    Json(state.bands().await.into_iter().collect::<BTreeMap<_, _>>())
}

/// Band history: `GET /api/v1/band-history`.
async fn band_history(State(state): State<Arc<MonitoringState>>) -> impl IntoResponse {
    Json(
        state
            .band_history()
            .await
            .into_iter()
            .collect::<BTreeMap<_, _>>(),
    )
}

/// Price-range distributions: `GET /api/v1/ranges`.
async fn ranges(State(state): State<Arc<MonitoringState>>) -> impl IntoResponse {
    Json(state.ranges().await.into_iter().collect::<BTreeMap<_, _>>())
}

/// Planned orders: `GET /api/v1/orders`.
async fn orders(State(state): State<Arc<MonitoringState>>) -> impl IntoResponse {
    Json(state.orders().await)
}

/// Bot-monitoring view: wallet, positions and placed orders (R6).
async fn trading(State(state): State<Arc<MonitoringState>>) -> impl IntoResponse {
    Json(serde_json::json!({
        "wallet": state.wallet().await,
        "positions": state.positions().await,
        "trades": state.trades().await,
    }))
}

/// Strategy decision log: `GET /api/v1/decisions` (REQ-023).
async fn decisions(State(state): State<Arc<MonitoringState>>) -> impl IntoResponse {
    Json(state.decisions().await)
}

/// Prediction venues behind the data feeds: `GET /api/v1/venues` (REQ-018).
async fn venues(State(state): State<Arc<MonitoringState>>) -> impl IntoResponse {
    Json(state.venues().await)
}

/// Venue-provided time+price history: `GET /api/v1/venue-history` (REQ-013).
async fn venue_history(State(state): State<Arc<MonitoringState>>) -> impl IntoResponse {
    Json(
        state
            .venue_history()
            .await
            .into_iter()
            .collect::<BTreeMap<_, _>>(),
    )
}

/// Everything at once: `GET /api/v1/overview`.
async fn overview(State(state): State<Arc<MonitoringState>>) -> impl IntoResponse {
    Json(OverviewResponse::from_state(&state).await)
}

/// The web view itself: `GET /`.
async fn index() -> Html<&'static str> {
    Html(INDEX_HTML)
}

/// Frontend script: `GET /app.js`.
async fn app_js() -> impl IntoResponse {
    (
        [(header::CONTENT_TYPE, "text/javascript; charset=utf-8")],
        APP_JS,
    )
}

/// Exchange-stream module: `GET /streams.js`.
async fn streams_js() -> impl IntoResponse {
    (
        [(header::CONTENT_TYPE, "text/javascript; charset=utf-8")],
        STREAMS_JS,
    )
}

/// Browser cache module: `GET /cache.js`.
async fn cache_js() -> impl IntoResponse {
    (
        [(header::CONTENT_TYPE, "text/javascript; charset=utf-8")],
        CACHE_JS,
    )
}

/// Frontend styles: `GET /styles.css`.
async fn styles_css() -> impl IntoResponse {
    (
        [(header::CONTENT_TYPE, "text/css; charset=utf-8")],
        STYLES_CSS,
    )
}

/// Static demo payload: `GET /data/overview.json`.
///
/// The committed demo JSON generated by `--monitor-export`, served so the
/// embedded frontend can fall back to demo data even when the API is
/// unreachable (e.g. the GitHub Pages deployment).
async fn demo_overview() -> impl IntoResponse {
    (
        [(header::CONTENT_TYPE, "application/json; charset=utf-8")],
        DEMO_OVERVIEW_JSON,
    )
}

/// Tiny inline SVG favicon: `GET /favicon.svg`.
///
/// Referenced by `<link rel="icon">` so browsers load it instead of probing
/// `/favicon.ico` (which would 404 on the static GitHub Pages deployment).
async fn favicon() -> impl IntoResponse {
    ([(header::CONTENT_TYPE, "image/svg+xml")], FAVICON_SVG)
}

/// Builds the monitoring router with the given shared state.
///
/// `cors` enables permissive CORS for development; it is off by default so
/// the API is only reachable same-origin (review item 17).
pub fn router(state: Arc<MonitoringState>, cors: bool) -> Router {
    let router = Router::new()
        .route("/api/v1/health", get(health))
        .route("/api/v1/metrics", get(metrics))
        .route("/api/v1/prices", get(prices))
        .route("/api/v1/history", get(history))
        .route("/api/v1/predictions", get(predictions))
        .route("/api/v1/bands", get(bands))
        .route("/api/v1/band-history", get(band_history))
        .route("/api/v1/ranges", get(ranges))
        .route("/api/v1/orders", get(orders))
        .route("/api/v1/decisions", get(decisions))
        .route("/api/v1/venues", get(venues))
        .route("/api/v1/venue-history", get(venue_history))
        .route("/api/v1/trading", get(trading))
        .route("/api/v1/overview", get(overview))
        .route("/", get(index))
        .route("/app.js", get(app_js))
        .route("/streams.js", get(streams_js))
        .route("/cache.js", get(cache_js))
        .route("/styles.css", get(styles_css))
        .route("/favicon.svg", get(favicon))
        .route("/data/overview.json", get(demo_overview));

    let router = if cors {
        router.layer(CorsLayer::permissive())
    } else {
        router
    };
    router.with_state(state)
}

/// Binds the monitoring server and serves until the listener fails.
///
/// # Errors
///
/// Returns an error if the socket cannot be bound or the server fails;
/// callers must propagate it so a bind failure exits non-zero.
pub async fn serve(
    state: Arc<MonitoringState>,
    bind: &str,
    port: u16,
    cors: bool,
) -> std::io::Result<()> {
    let addr = format!("{bind}:{port}");
    let listener = tokio::net::TcpListener::bind(&addr).await?;
    tracing::info!("Monitoring web view listening on http://{addr}");
    axum::serve(listener, router(state, cors)).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::Money;
    use axum::http::StatusCode;
    use rust_decimal_macros::dec;
    use tower::ServiceExt;

    fn request(uri: &str) -> axum::http::Request<axum::body::Body> {
        axum::http::Request::builder()
            .uri(uri)
            .body(axum::body::Body::empty())
            .unwrap()
    }

    async fn body_json(response: axum::http::Response<axum::body::Body>) -> serde_json::Value {
        let bytes = axum::body::to_bytes(response.into_body(), 1024 * 1024)
            .await
            .unwrap();
        serde_json::from_slice(&bytes).unwrap()
    }

    async fn body_text(response: axum::http::Response<axum::body::Body>) -> String {
        let bytes = axum::body::to_bytes(response.into_body(), 1024 * 1024)
            .await
            .unwrap();
        String::from_utf8_lossy(&bytes).into_owned()
    }

    async fn populated_state() -> Arc<MonitoringState> {
        let state = Arc::new(MonitoringState::new());
        state
            .record_price(PricePoint {
                symbol: "BTC-USD".to_string(),
                last_price: Money::new(dec!(50_000), "USD"),
                bid: None,
                ask: None,
                high_24h: None,
                low_24h: None,
                updated_at: Utc::now(),
            })
            .await;
        state.record_refresh().await;
        state
    }

    #[tokio::test]
    async fn health_returns_ok() {
        let app = router(Arc::new(MonitoringState::new()), false);
        let response = app.oneshot(request("/api/v1/health")).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let json = body_json(response).await;
        assert_eq!(json["status"], "ok");
        assert!(json["version"].as_str().is_some());
        assert_eq!(json["refresh_count"], 0);
        assert!(json["feeds"].is_object());
    }

    #[tokio::test]
    async fn health_reports_degraded_feeds() {
        let state = MonitoringState::new();
        state
            .record_feed_failure("exchange", "boom", Utc::now())
            .await;
        let app = router(Arc::new(state), false);
        let response = app.oneshot(request("/api/v1/health")).await.unwrap();
        let json = body_json(response).await;
        assert_eq!(json["status"], "degraded");
        assert_eq!(json["feeds"]["exchange"]["up"], false);
        assert_eq!(json["feeds"]["exchange"]["last_error"], "boom");
    }

    #[tokio::test]
    async fn metrics_render_prometheus_text() {
        let state = populated_state().await;
        state.record_feed_success("exchange", Utc::now()).await;
        let app = router(state, false);
        let response = app.oneshot(request("/api/v1/metrics")).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let text = body_text(response).await;
        assert!(text.contains("trader_bot_refresh_total 1"));
        assert!(text.contains("trader_bot_price_last{symbol=\"BTC-USD\"} 50000"));
        assert!(text.contains("trader_bot_feed_up{feed=\"exchange\"} 1"));
        assert!(text.contains("# TYPE trader_bot_refresh_total counter"));
    }

    #[tokio::test]
    async fn prices_endpoint_lists_state() {
        let app = router(populated_state().await, false);
        let response = app.oneshot(request("/api/v1/prices")).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let json = body_json(response).await;
        assert_eq!(json.as_array().unwrap().len(), 1);
        assert_eq!(json[0]["symbol"], "BTC-USD");
    }

    #[tokio::test]
    async fn overview_contains_all_sections() {
        let app = router(populated_state().await, false);
        let response = app.oneshot(request("/api/v1/overview")).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let json = body_json(response).await;
        assert!(json["prices"].is_array());
        assert!(json["history"].is_object());
        assert!(json["predictions"].is_object());
        assert!(json["bands"].is_object());
        assert!(json["band_history"].is_object());
        assert!(json["ranges"].is_object());
        assert!(json["orders"].is_object());
        assert!(json["positions"].is_array());
        assert!(json["trades"].is_array());
        assert!(json["updated_at"].is_string());
    }

    #[tokio::test]
    async fn trading_endpoint_serves_wallet_positions_and_trades() {
        let app = router(populated_state().await, false);
        let response = app.oneshot(request("/api/v1/trading")).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let json = body_json(response).await;
        assert!(json["wallet"].is_null());
        assert!(json["positions"].is_array());
        assert!(json["trades"].is_array());
    }

    #[tokio::test]
    async fn index_serves_frontend_html() {
        let app = router(Arc::new(MonitoringState::new()), false);
        let response = app.oneshot(request("/")).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let bytes = axum::body::to_bytes(response.into_body(), 1024 * 1024)
            .await
            .unwrap();
        let html = String::from_utf8_lossy(&bytes);
        assert!(html.contains("<div id=\"root\">"));
        assert!(html.contains("app.js"));
    }

    #[tokio::test]
    async fn static_assets_have_content_types() {
        let app = router(Arc::new(MonitoringState::new()), false);

        let response = app.clone().oneshot(request("/app.js")).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(
            response.headers()[header::CONTENT_TYPE],
            "text/javascript; charset=utf-8"
        );

        let response = app.oneshot(request("/styles.css")).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(
            response.headers()[header::CONTENT_TYPE],
            "text/css; charset=utf-8"
        );
    }

    #[tokio::test]
    async fn cors_is_off_by_default() {
        let app = router(Arc::new(MonitoringState::new()), false);
        let response = app
            .oneshot(
                axum::http::Request::builder()
                    .uri("/api/v1/health")
                    .header(header::ORIGIN, "http://example.com")
                    .body(axum::body::Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert!(
            response
                .headers()
                .get(header::ACCESS_CONTROL_ALLOW_ORIGIN)
                .is_none(),
            "CORS must be disabled unless --monitor-cors is set"
        );
    }

    #[tokio::test]
    async fn cors_can_be_enabled() {
        let app = router(Arc::new(MonitoringState::new()), true);
        let response = app
            .oneshot(
                axum::http::Request::builder()
                    .uri("/api/v1/health")
                    .header(header::ORIGIN, "http://example.com")
                    .body(axum::body::Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert!(response
            .headers()
            .contains_key(header::ACCESS_CONTROL_ALLOW_ORIGIN));
    }

    #[tokio::test]
    async fn unknown_api_path_is_not_found() {
        let app = router(Arc::new(MonitoringState::new()), false);
        let response = app.oneshot(request("/api/v1/nope")).await.unwrap();
        assert_eq!(response.status(), StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn demo_overview_route_serves_committed_json() {
        let app = router(Arc::new(MonitoringState::new()), false);
        let response = app.oneshot(request("/data/overview.json")).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(
            response.headers()[header::CONTENT_TYPE],
            "application/json; charset=utf-8"
        );
        let json = body_json(response).await;
        assert!(json["prices"].is_array());
        assert!(json["history"]["BTC-USD"].is_array());
        assert!(json["band_history"]["BTC-USD"].is_array());
        assert!(json["orders"]["orders"]["monitor_account"].is_array());
    }

    #[test]
    fn committed_demo_file_matches_overview_shape() {
        let json: serde_json::Value = serde_json::from_str(DEMO_OVERVIEW_JSON).unwrap();
        assert!(json["prices"].is_array());
        assert!(json["history"].is_object());
        assert!(json["predictions"].is_object());
        assert!(json["bands"].is_object());
        assert!(json["band_history"].is_object());
        assert!(json["ranges"].is_object());
        assert!(json["orders"].is_object());
        assert!(json["positions"].is_array());
        assert!(json["trades"].is_array());
        assert!(json["updated_at"].is_string());
    }
}
