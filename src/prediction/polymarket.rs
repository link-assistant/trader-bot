//! Polymarket prediction-market provider.
//!
//! Talks to Polymarket's two public APIs without authentication:
//!
//! - **Gamma API** (`https://gamma-api.polymarket.com`) — market metadata:
//!   - `GET /markets?slug={slug}` — markets by slug (returns an array;
//!     closed markets are not returned by the slug lookup)
//!   - `GET /markets?id={id}&id={id}` — batch lookup by numeric market id
//!     (repeated `id` query parameters)
//!   - `GET /public-search?q={term}&limit_per_type={n}` — free-text search;
//!     the response nests markets under `events[].markets[]`
//! - **Data API** (`https://data-api.polymarket.com`) — venue price history:
//!   - `GET /v2/prices-history?token_id={token}&interval=1d` — the CLOB
//!     price history for one outcome token (REQ-013). Response shape:
//!     `{"data": [{"timestamp": <unix secs>, "price": 0.51,
//!     "resolution_seconds": 60}, ...], "pagination": {...}}`. The endpoint
//!     is rate-limited (HTTP 429 with `Retry-After`) and caps the window at
//!     15 days, so `market_history` asks for a single recent interval.
//!
//! Gamma encodes list fields (`outcomes`, `outcomePrices`, `clobTokenIds`)
//! as JSON-encoded strings inside the market object, e.g.
//! `"[\"Yes\", \"No\"]"` — [`parse_json_array`] decodes them leniently.
//!
//! Binary price-level markets ("Will BTC be above $100k?") carry no
//! structured strike field, so [`parse_strike_from_question`] (shared with
//! the Manifold provider) extracts the dollar threshold from the question.

use std::collections::HashMap;

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use serde::Deserialize;

use super::manifold::parse_strike_from_question;
use super::{
    PredictionError, PredictionMarket, PredictionMarketInfo, PredictionMarketProvider,
    PredictionResult, VenuePricePoint,
};

/// Default base URL of the Polymarket Gamma API (market metadata).
pub const DEFAULT_GAMMA_BASE_URL: &str = "https://gamma-api.polymarket.com";

/// Default base URL of the Polymarket Data API (price history).
pub const DEFAULT_DATA_BASE_URL: &str = "https://data-api.polymarket.com";

/// Maximum number of market ids per batched Gamma request.
const MAX_IDS_BATCH: usize = 20;

/// History interval requested by `market_history` (Data API window).
const HISTORY_INTERVAL: &str = "1d";

/// Raw market payload returned by the Gamma API.
///
/// List fields (`outcomes`, `outcomePrices`, `clobTokenIds`) arrive as
/// JSON-encoded strings, not arrays.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct GammaMarket {
    id: String,
    slug: String,
    question: String,
    #[serde(default)]
    description: Option<String>,
    #[serde(default)]
    outcomes: Option<String>,
    #[serde(default)]
    outcome_prices: Option<String>,
    #[serde(default)]
    clob_token_ids: Option<String>,
    #[serde(default)]
    last_trade_price: Option<f64>,
    #[serde(default)]
    volume: Option<String>,
    #[serde(default)]
    volume_num: Option<f64>,
    #[serde(default)]
    liquidity_num: Option<f64>,
    #[serde(default)]
    end_date: Option<String>,
    #[serde(default)]
    closed: Option<bool>,
}

/// One point of the Data API `prices-history` response.
#[derive(Debug, Deserialize)]
struct HistoryPoint {
    /// Unix seconds of the observation.
    timestamp: i64,
    /// Token price at that time.
    price: f64,
}

/// One entry of the Data API `prices-history` response body.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct PricesHistoryResponse {
    #[serde(default)]
    data: Vec<HistoryPoint>,
}

/// Search response: markets nested under events.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SearchResponse {
    #[serde(default)]
    events: Vec<SearchEvent>,
}

/// One event of the public-search response.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SearchEvent {
    #[serde(default)]
    markets: Vec<GammaMarket>,
}

/// Decodes a Gamma list field, which is a JSON-encoded string array.
///
/// Lenient: any malformed value decodes to an empty list (the provider
/// degrades to fallbacks instead of failing the whole market).
fn parse_json_array(value: Option<&str>) -> Vec<String> {
    value
        .and_then(|raw| serde_json::from_str::<Vec<String>>(raw).ok())
        .unwrap_or_default()
}

/// Returns the price of the first outcome (the "Yes" leg of binary markets).
fn first_outcome_price(market: &GammaMarket) -> Option<f64> {
    parse_json_array(market.outcome_prices.as_deref())
        .first()
        .and_then(|raw| raw.parse::<f64>().ok())
        .or(market.last_trade_price)
}

/// Returns the CLOB token id of the first outcome (the "Yes" leg).
fn first_clob_token(market: &GammaMarket) -> Option<String> {
    parse_json_array(market.clob_token_ids.as_deref())
        .into_iter()
        .next()
        .filter(|token| !token.is_empty())
}

/// Parses an ISO-8601 timestamp, falling back to `None` for bad values.
fn parse_timestamp(value: Option<&str>) -> Option<DateTime<Utc>> {
    value
        .and_then(|raw| DateTime::parse_from_rfc3339(raw).ok())
        .map(DateTime::from)
}

/// Converts a raw Gamma market into the common [`PredictionMarket`] type.
fn convert_market(market: GammaMarket) -> PredictionMarket {
    let probability = first_outcome_price(&market).unwrap_or(0.5).clamp(0.0, 1.0);
    let outcome = parse_json_array(market.outcomes.as_deref())
        .into_iter()
        .next();
    let volume = market
        .volume_num
        .or_else(|| {
            market
                .volume
                .as_deref()
                .and_then(|raw| raw.parse::<f64>().ok())
        })
        .unwrap_or(0.0);
    PredictionMarket {
        id: market.id.clone(),
        slug: market.slug.clone(),
        question: market.question.clone(),
        description: market.description.clone(),
        outcome,
        probability,
        strike: parse_strike_from_question(&market.question),
        volume,
        liquidity: market.liquidity_num.unwrap_or(0.0),
        created_time: DateTime::UNIX_EPOCH,
        close_time: parse_timestamp(market.end_date.as_deref()),
        is_resolved: market.closed.unwrap_or(false),
        oracle_price: None,
        oracle_currency: None,
        url: format!("https://polymarket.com/market/{}", market.slug),
        provider: "POLYMARKET".to_string(),
    }
}

/// Provider for the Polymarket prediction market (https://polymarket.com).
#[derive(Debug, Clone)]
pub struct PolymarketProvider {
    info: PredictionMarketInfo,
    client: reqwest::Client,
    gamma_base_url: String,
    data_base_url: String,
}

impl PolymarketProvider {
    /// Creates a provider pointed at the public Polymarket APIs.
    #[must_use]
    pub fn new() -> Self {
        Self::with_base_urls(DEFAULT_GAMMA_BASE_URL, DEFAULT_DATA_BASE_URL)
    }

    /// Creates a provider pointed at custom base URLs (useful for tests).
    #[must_use]
    pub fn with_base_urls(
        gamma_base_url: impl Into<String>,
        data_base_url: impl Into<String>,
    ) -> Self {
        Self {
            info: PredictionMarketInfo::new("POLYMARKET", "Polymarket", "https://polymarket.com"),
            client: reqwest::Client::new(),
            gamma_base_url: gamma_base_url.into(),
            data_base_url: data_base_url.into(),
        }
    }

    /// Returns the configured Gamma base URL.
    #[must_use]
    pub fn gamma_base_url(&self) -> &str {
        &self.gamma_base_url
    }

    /// Returns the configured Data API base URL.
    #[must_use]
    pub fn data_base_url(&self) -> &str {
        &self.data_base_url
    }

    /// Fetches markets by slug from the Gamma API.
    async fn fetch_markets_by_slug(&self, slug: &str) -> PredictionResult<Vec<GammaMarket>> {
        let url = format!("{}/markets", self.gamma_base_url);
        let response = self
            .client
            .get(url)
            .query(&[("slug", slug)])
            .send()
            .await?
            .error_for_status()?;
        let markets: Vec<GammaMarket> = response.json().await?;
        Ok(markets)
    }

    /// Fetches the venue-provided price history for one outcome token
    /// (REQ-013): the Data API CLOB price history, one recent interval.
    pub async fn token_history(&self, token_id: &str) -> PredictionResult<Vec<VenuePricePoint>> {
        let url = format!("{}/v2/prices-history", self.data_base_url);
        let response = self
            .client
            .get(url)
            .query(&[("token_id", token_id), ("interval", HISTORY_INTERVAL)])
            .send()
            .await?
            .error_for_status()?;
        let history: PricesHistoryResponse = response.json().await?;
        Ok(history
            .data
            .into_iter()
            .filter_map(|point| {
                DateTime::from_timestamp(point.timestamp, 0).map(|timestamp| VenuePricePoint {
                    timestamp,
                    price: point.price,
                    provider: self.info.id.clone(),
                })
            })
            .collect())
    }
}

impl Default for PolymarketProvider {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl PredictionMarketProvider for PolymarketProvider {
    fn info(&self) -> &PredictionMarketInfo {
        &self.info
    }

    async fn ping(&self) -> PredictionResult<()> {
        let url = format!("{}/markets", self.gamma_base_url);
        self.client
            .get(url)
            .query(&[("limit", "1")])
            .send()
            .await?
            .error_for_status()?;
        Ok(())
    }

    async fn get_market(&self, slug: &str) -> PredictionResult<PredictionMarket> {
        let markets = self.fetch_markets_by_slug(slug).await?;
        markets
            .into_iter()
            .next()
            .map(convert_market)
            .ok_or_else(|| PredictionError::MarketNotFound(slug.to_string()))
    }

    async fn search_markets(
        &self,
        term: &str,
        limit: u32,
    ) -> PredictionResult<Vec<PredictionMarket>> {
        let url = format!("{}/public-search", self.gamma_base_url);
        let limit_str = limit.to_string();
        let response = self
            .client
            .get(url)
            .query(&[("q", term), ("limit_per_type", limit_str.as_str())])
            .send()
            .await?
            .error_for_status()?;
        let search: SearchResponse = response.json().await?;
        let markets: Vec<PredictionMarket> = search
            .events
            .into_iter()
            .flat_map(|event| event.markets)
            .map(convert_market)
            .take(limit as usize)
            .collect();
        Ok(markets)
    }

    async fn get_probabilities(
        &self,
        market_ids: &[String],
    ) -> PredictionResult<HashMap<String, f64>> {
        let mut result = HashMap::new();
        let url = format!("{}/markets", self.gamma_base_url);
        for chunk in market_ids.chunks(MAX_IDS_BATCH) {
            // Gamma accepts repeated `id` query parameters for batch lookup.
            let params: Vec<(&str, &str)> = chunk.iter().map(|id| ("id", id.as_str())).collect();
            let response = self
                .client
                .get(&url)
                .query(&params)
                .send()
                .await?
                .error_for_status()?;
            let markets: Vec<GammaMarket> = response.json().await?;
            for market in markets {
                if let Some(probability) = first_outcome_price(&market) {
                    result.insert(market.id, probability.clamp(0.0, 1.0));
                }
            }
        }
        Ok(result)
    }

    async fn market_history(&self, slug: &str) -> PredictionResult<Vec<VenuePricePoint>> {
        // Resolve the slug to its "Yes" outcome token, then pull the venue's
        // CLOB price history for that token.
        let markets = self.fetch_markets_by_slug(slug).await?;
        let Some(market) = markets.into_iter().next() else {
            return Err(PredictionError::MarketNotFound(slug.to_string()));
        };
        let Some(token) = first_clob_token(&market) else {
            return Ok(Vec::new());
        };
        self.token_history(&token).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn market_json(extra: &str) -> serde_json::Value {
        serde_json::from_str(&format!(
            r#"{{
                "id": "7770268",
                "slug": "test-market",
                "question": "Will Bitcoin be above $55,000?",
                "outcomes": "[\"Yes\", \"No\"]",
                "outcomePrices": "[\"0.725\", \"0.275\"]",
                "clobTokenIds": "[\"token-yes\", \"token-no\"]",
                "lastTradePrice": 0.74,
                "volumeNum": 4565247.4,
                "liquidityNum": 81953.3,
                "endDate": "2026-12-31T12:00:00Z",
                "closed": false
                {extra}
            }}"#
        ))
        .unwrap()
    }

    #[test]
    fn parses_binary_market_with_json_encoded_lists() {
        let raw: GammaMarket = serde_json::from_value(market_json("")).unwrap();
        let market = convert_market(raw);
        assert_eq!(market.id, "7770268");
        assert!((market.probability - 0.725).abs() < f64::EPSILON);
        assert_eq!(market.outcome.as_deref(), Some("Yes"));
        assert_eq!(market.provider, "POLYMARKET");
        assert!(market.close_time.is_some());
        // Strike comes from the question text ("above $55,000").
        assert_eq!(
            market.strike,
            Some(rust_decimal::Decimal::from_f64_retain(55_000.0).unwrap())
        );
    }

    #[test]
    fn probability_falls_back_to_last_trade_price() {
        let raw: GammaMarket = serde_json::from_value(serde_json::json!({
            "id": "x", "slug": "y", "question": "z",
            "outcomePrices": "not-json", "lastTradePrice": 0.31
        }))
        .unwrap();
        let market = convert_market(raw);
        assert!((market.probability - 0.31).abs() < f64::EPSILON);
        assert!(market.outcome.is_none());
    }

    #[test]
    fn probability_defaults_to_neutral_when_nothing_parses() {
        let raw: GammaMarket = serde_json::from_value(serde_json::json!({
            "id": "x", "slug": "y", "question": "z"
        }))
        .unwrap();
        let market = convert_market(raw);
        assert!((market.probability - 0.5).abs() < f64::EPSILON);
        assert!(!market.is_resolved);
        assert!(market.close_time.is_none());
    }

    #[test]
    fn provider_can_be_constructed() {
        let provider = PolymarketProvider::new();
        assert_eq!(provider.id(), "POLYMARKET");
        assert_eq!(provider.gamma_base_url(), DEFAULT_GAMMA_BASE_URL);
        assert_eq!(provider.data_base_url(), DEFAULT_DATA_BASE_URL);
        let custom = PolymarketProvider::with_base_urls("http://gamma.test", "http://data.test");
        assert_eq!(custom.gamma_base_url(), "http://gamma.test");
        assert_eq!(custom.data_base_url(), "http://data.test");
    }

    /// Binds a fixture router to an ephemeral port and returns its base URL.
    async fn spawn_fixture(app: axum::Router) -> String {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("bind fixture server");
        let addr = listener.local_addr().expect("local addr");
        tokio::spawn(async move {
            axum::serve(listener, app).await.expect("serve fixture");
        });
        format!("http://{addr}")
    }

    #[tokio::test]
    async fn market_lookup_by_slug() {
        let app = axum::Router::new().route(
            "/markets",
            axum::routing::get(
                |axum::extract::RawQuery(query): axum::extract::RawQuery| async move {
                    let query = query.unwrap_or_default();
                    if query.contains("slug=test-market") {
                        axum::Json(vec![market_json("")])
                    } else {
                        axum::Json(Vec::<serde_json::Value>::new())
                    }
                },
            ),
        );
        let base_url = spawn_fixture(app).await;
        let provider = PolymarketProvider::with_base_urls(base_url.clone(), base_url);

        let market = provider.get_market("test-market").await.unwrap();
        assert_eq!(market.id, "7770268");
        assert!((market.probability - 0.725).abs() < f64::EPSILON);

        let error = provider.get_market("missing").await.unwrap_err();
        assert!(matches!(error, PredictionError::MarketNotFound(_)));
    }

    #[tokio::test]
    async fn batch_probabilities_use_repeated_id_params() {
        // Records the raw query so we can assert ids arrive as repeated
        // `id=` parameters (Gamma's batch-lookup shape).
        let app = axum::Router::new().route(
            "/markets",
            axum::routing::get(|axum::extract::RawQuery(query): axum::extract::RawQuery| async move {
                let query = query.unwrap_or_default();
                let mut ids: Vec<String> = Vec::new();
                for pair in query.split('&') {
                    if let Some(id) = pair.strip_prefix("id=") {
                        ids.push(id.to_string());
                    }
                }
                let markets: Vec<serde_json::Value> = ids
                    .iter()
                    .enumerate()
                    .map(|(index, id)| {
                        serde_json::json!({
                            "id": id,
                            "slug": format!("market-{index}"),
                            "question": "q",
                            "outcomePrices": format!(r#"["{}", "0"]"#, f64::from((index + 3) as u8) / 10.0),
                        })
                    })
                    .collect();
                axum::Json(markets)
            }),
        );
        let base_url = spawn_fixture(app).await;
        let provider = PolymarketProvider::with_base_urls(base_url.clone(), base_url);

        let ids = vec!["7770268".to_string(), "561277".to_string()];
        let probs = provider.get_probabilities(&ids).await.unwrap();
        assert_eq!(probs.len(), 2);
        assert!((probs["7770268"] - 0.3).abs() < f64::EPSILON);
        assert!((probs["561277"] - 0.4).abs() < f64::EPSILON);
    }

    #[tokio::test]
    async fn market_history_resolves_slug_to_token_history() {
        let app = axum::Router::new()
            .route(
                "/markets",
                axum::routing::get(|| async move { axum::Json(vec![market_json("")]) }),
            )
            .route(
                "/v2/prices-history",
                axum::routing::get(
                    |axum::extract::RawQuery(query): axum::extract::RawQuery| async move {
                        let query = query.unwrap_or_default();
                        // The fixture asserts the token id was forwarded.
                        assert!(query.contains("token_id=token-yes"));
                        assert!(query.contains("interval=1d"));
                        axum::Json(serde_json::json!({
                            "data": [
                                {"timestamp": 1797084900i64, "price": 0.51, "resolution_seconds": 60},
                                {"timestamp": 1797084960i64, "price": 0.53, "resolution_seconds": 60}
                            ],
                            "pagination": {"limit": 10000, "offset": 0, "has_more": false}
                        }))
                    },
                ),
            );
        let base_url = spawn_fixture(app).await;
        let provider = PolymarketProvider::with_base_urls(base_url.clone(), base_url);

        let points = provider.market_history("test-market").await.unwrap();
        assert_eq!(points.len(), 2);
        assert!((points[0].price - 0.51).abs() < f64::EPSILON);
        assert_eq!(points[0].provider, "POLYMARKET");
        assert!(points[1].timestamp > points[0].timestamp);
    }

    #[tokio::test]
    async fn search_flattens_event_markets() {
        let app = axum::Router::new().route(
            "/public-search",
            axum::routing::get(|| async move {
                axum::Json(serde_json::json!({
                    "events": [
                        {"markets": [market_json(""), market_json(r#","id": "2""#)]}
                    ]
                }))
            }),
        );
        let base_url = spawn_fixture(app).await;
        let provider = PolymarketProvider::with_base_urls(base_url.clone(), base_url);

        let markets = provider.search_markets("bitcoin", 10).await.unwrap();
        assert_eq!(markets.len(), 2);
        assert_eq!(markets[0].provider, "POLYMARKET");
    }
}
