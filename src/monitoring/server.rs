//! HTTP server for the monitoring web view (issue #14).
//!
//! Serves a small JSON API plus the embedded React frontend:
//!
//! - `GET /api/v1/health` — liveness probe
//! - `GET /api/v1/prices` — latest exchange prices
//! - `GET /api/v1/history` — exchange price time series per symbol
//! - `GET /api/v1/predictions` — prediction snapshot history per symbol
//! - `GET /api/v1/bands` — derived likelihood bands (chart stripes)
//! - `GET /api/v1/band-history` — likelihood band history per symbol
//! - `GET /api/v1/orders` — the bot's planned orders
//! - `GET /api/v1/overview` — everything above in one payload
//! - `GET /`, `/app.js`, `/styles.css` — the web view itself

use std::collections::HashMap;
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

use super::state::{BandHistoryEntry, MonitoringState, PricePoint};
use crate::domain::PlannedOrders;
use crate::prediction::{LikelihoodBand, PredictionSnapshot};

/// Embedded frontend assets (no build step required).
const INDEX_HTML: &str = include_str!("../../web/index.html");
const APP_JS: &str = include_str!("../../web/app.js");
const STYLES_CSS: &str = include_str!("../../web/styles.css");

/// Liveness probe response.
#[derive(Debug, Serialize)]
struct HealthResponse {
    /// Always `"ok"` when the server answers.
    status: &'static str,
    /// Crate version.
    version: &'static str,
}

/// Aggregated payload served at `/api/v1/overview`.
#[derive(Debug, Serialize)]
struct OverviewResponse {
    /// Latest exchange prices.
    prices: Vec<PricePoint>,
    /// Exchange price time series per symbol.
    history: HashMap<String, Vec<PricePoint>>,
    /// Prediction snapshot history per symbol.
    predictions: HashMap<String, Vec<PredictionSnapshot>>,
    /// Latest likelihood bands per symbol.
    bands: HashMap<String, Vec<LikelihoodBand>>,
    /// Likelihood band history per symbol (chart stripes).
    band_history: HashMap<String, Vec<BandHistoryEntry>>,
    /// Planned orders.
    orders: PlannedOrders,
    /// When the state was last refreshed.
    updated_at: Option<DateTime<Utc>>,
}

/// Health probe: `GET /api/v1/health`.
async fn health() -> impl IntoResponse {
    Json(HealthResponse {
        status: "ok",
        version: crate::VERSION,
    })
}

/// Latest prices: `GET /api/v1/prices`.
async fn prices(State(state): State<Arc<MonitoringState>>) -> impl IntoResponse {
    Json(state.prices().await)
}

/// Price time series: `GET /api/v1/history`.
async fn history(State(state): State<Arc<MonitoringState>>) -> impl IntoResponse {
    Json(state.all_price_history().await)
}

/// Prediction history: `GET /api/v1/predictions`.
async fn predictions(State(state): State<Arc<MonitoringState>>) -> impl IntoResponse {
    Json(state.predictions().await)
}

/// Latest likelihood bands: `GET /api/v1/bands`.
async fn bands(State(state): State<Arc<MonitoringState>>) -> impl IntoResponse {
    Json(state.bands().await)
}

/// Band history: `GET /api/v1/band-history`.
async fn band_history(State(state): State<Arc<MonitoringState>>) -> impl IntoResponse {
    Json(state.band_history().await)
}

/// Planned orders: `GET /api/v1/orders`.
async fn orders(State(state): State<Arc<MonitoringState>>) -> impl IntoResponse {
    Json(state.orders().await)
}

/// Everything at once: `GET /api/v1/overview`.
async fn overview(State(state): State<Arc<MonitoringState>>) -> impl IntoResponse {
    Json(OverviewResponse {
        prices: state.prices().await,
        history: state.all_price_history().await,
        predictions: state.predictions().await,
        bands: state.bands().await,
        band_history: state.band_history().await,
        orders: state.orders().await,
        updated_at: state.updated_at().await,
    })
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

/// Frontend styles: `GET /styles.css`.
async fn styles_css() -> impl IntoResponse {
    (
        [(header::CONTENT_TYPE, "text/css; charset=utf-8")],
        STYLES_CSS,
    )
}

/// Builds the monitoring router with the given shared state.
pub fn router(state: Arc<MonitoringState>) -> Router {
    Router::new()
        .route("/api/v1/health", get(health))
        .route("/api/v1/prices", get(prices))
        .route("/api/v1/history", get(history))
        .route("/api/v1/predictions", get(predictions))
        .route("/api/v1/bands", get(bands))
        .route("/api/v1/band-history", get(band_history))
        .route("/api/v1/orders", get(orders))
        .route("/api/v1/overview", get(overview))
        .route("/", get(index))
        .route("/app.js", get(app_js))
        .route("/styles.css", get(styles_css))
        .layer(CorsLayer::permissive())
        .with_state(state)
}

/// Binds the monitoring server and serves until the listener fails.
///
/// # Errors
///
/// Returns an error if the socket cannot be bound or the server fails.
pub async fn serve(state: Arc<MonitoringState>, bind: &str, port: u16) -> std::io::Result<()> {
    let addr = format!("{bind}:{port}");
    let listener = tokio::net::TcpListener::bind(&addr).await?;
    tracing::info!("Monitoring web view listening on http://{addr}");
    axum::serve(listener, router(state)).await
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
        state
    }

    #[tokio::test]
    async fn health_returns_ok() {
        let app = router(Arc::new(MonitoringState::new()));
        let response = app.oneshot(request("/api/v1/health")).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let json = body_json(response).await;
        assert_eq!(json["status"], "ok");
        assert!(json["version"].as_str().is_some());
    }

    #[tokio::test]
    async fn prices_endpoint_lists_state() {
        let app = router(populated_state().await);
        let response = app.oneshot(request("/api/v1/prices")).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let json = body_json(response).await;
        assert_eq!(json.as_array().unwrap().len(), 1);
        assert_eq!(json[0]["symbol"], "BTC-USD");
    }

    #[tokio::test]
    async fn overview_contains_all_sections() {
        let app = router(populated_state().await);
        let response = app.oneshot(request("/api/v1/overview")).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let json = body_json(response).await;
        assert!(json["prices"].is_array());
        assert!(json["history"].is_object());
        assert!(json["predictions"].is_object());
        assert!(json["bands"].is_object());
        assert!(json["band_history"].is_object());
        assert!(json["orders"].is_object());
        assert!(json["updated_at"].is_string());
    }

    #[tokio::test]
    async fn index_serves_frontend_html() {
        let app = router(Arc::new(MonitoringState::new()));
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
        let app = router(Arc::new(MonitoringState::new()));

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
    async fn unknown_api_path_is_not_found() {
        let app = router(Arc::new(MonitoringState::new()));
        let response = app.oneshot(request("/api/v1/nope")).await.unwrap();
        assert_eq!(response.status(), StatusCode::NOT_FOUND);
    }
}
