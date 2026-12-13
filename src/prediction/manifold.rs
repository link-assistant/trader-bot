//! Manifold prediction-market provider.
//!
//! Talks to the public Manifold REST API (`https://api.manifold.markets/v0`)
//! without authentication. Verified endpoints:
//!
//! - `GET /markets?limit=N` — recently updated markets (used for `ping`)
//! - `GET /slug/{slug}` — a single market by slug
//! - `GET /search-markets?term=&limit=` — free-text market search
//! - `GET /market-probs?ids[]=a&ids[]=b` — batch probabilities (max 100 ids).
//!   The ids must be passed as repeated `ids[]` query parameters; a bare
//!   `ids` scalar (even a single id) or a comma-joined list is rejected with
//!   HTTP 400 ("Expected array, received string"). The response maps each id
//!   to `{"prob": 0.28}`.
//!
//! Price/perpetual markets (`outcomeType: "PERP"`) expose an `oraclePrice`
//! and long/short pools but no `probability`; for those we derive a bullish
//! likelihood proxy from the pool ratio so the chart still has an opacity
//! value to render.
//!
//! Binary price-level markets ("Will BTC be above $55k …?") carry no
//! structured strike field, so [`parse_strike_from_question`] extracts the
//! dollar threshold from the question text as a heuristic.
//!
//! Manifold has no per-market history endpoint, but its oracle feeds do
//! ([`GET /v0/get-oracle-price-series`]): the venue-provided time+price
//! series backing its price markets (REQ-013). [`ManifoldProvider::
//! market_history`] maps a tracked symbol onto the matching oracle feed.

use std::collections::HashMap;

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use rust_decimal::Decimal;
use serde::Deserialize;

use super::{
    PredictionMarket, PredictionMarketInfo, PredictionMarketProvider, PredictionResult,
    VenuePricePoint,
};

/// Default base URL of the Manifold public API.
pub const DEFAULT_BASE_URL: &str = "https://api.manifold.markets/v0";

/// Maximum number of market ids per `market-probs` request.
const MAX_PROBS_BATCH: usize = 100;

/// Oracle-feed bucket size for `market_history` (seconds).
const ORACLE_BUCKET_SECONDS: i64 = 300;

/// Maximum oracle-feed points per `market_history` request.
const ORACLE_HISTORY_LIMIT: u32 = 500;

/// Raw market payload returned by the Manifold API.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ManifoldMarket {
    id: String,
    slug: String,
    question: String,
    #[serde(default)]
    description: Option<serde_json::Value>,
    #[serde(default)]
    outcome: Option<String>,
    #[serde(default)]
    probability: Option<f64>,
    #[serde(default)]
    volume: Option<f64>,
    #[serde(default)]
    liquidity: Option<f64>,
    #[serde(default)]
    created_time: Option<i64>,
    #[serde(default)]
    close_time: Option<i64>,
    #[serde(default)]
    is_resolved: Option<bool>,
    #[serde(default)]
    oracle_price: Option<f64>,
    #[serde(default)]
    pool_long: Option<f64>,
    #[serde(default)]
    pool_short: Option<f64>,
    #[serde(default)]
    url: Option<String>,
}

/// One entry of the `market-probs` response: `{"prob": 0.28}`.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ManifoldProb {
    /// Quoted probability, absent for markets without one (e.g. perps).
    prob: Option<f64>,
}

/// One entry of the `get-oracle-price-series` response: `{"ts": …, "price": …}`.
#[derive(Debug, Deserialize)]
struct OraclePoint {
    /// Millisecond epoch timestamp of the observation.
    ts: i64,
    /// Oracle price at that time.
    price: f64,
}

/// Maps a market question onto Manifold's oracle feed id (e.g. "btc-usd").
///
/// Whole-token matching so words like "whether" are not mistaken for "eth".
fn oracle_feed_id(question: &str) -> Option<&'static str> {
    let tokens: Vec<String> = question
        .to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|token| !token.is_empty())
        .map(str::to_string)
        .collect();
    if tokens
        .iter()
        .any(|token| token == "bitcoin" || token == "btc")
    {
        Some("btc-usd")
    } else if tokens
        .iter()
        .any(|token| token == "ethereum" || token == "eth")
    {
        Some("eth-usd")
    } else if tokens
        .iter()
        .any(|token| token == "solana" || token == "sol")
    {
        Some("sol-usd")
    } else {
        None
    }
}

/// Provider for the Manifold prediction market (https://manifold.markets).
#[derive(Debug, Clone)]
pub struct ManifoldProvider {
    info: PredictionMarketInfo,
    client: reqwest::Client,
    base_url: String,
}

impl ManifoldProvider {
    /// Creates a provider pointed at the public Manifold API.
    #[must_use]
    pub fn new() -> Self {
        Self::with_base_url(DEFAULT_BASE_URL)
    }

    /// Creates a provider pointed at a custom base URL (useful for tests).
    #[must_use]
    pub fn with_base_url(base_url: impl Into<String>) -> Self {
        let base_url = base_url.into();
        Self {
            info: PredictionMarketInfo::new(
                "MANIFOLD",
                "Manifold Markets",
                "https://manifold.markets",
            ),
            client: reqwest::Client::new(),
            base_url,
        }
    }

    /// Returns the configured base URL.
    #[must_use]
    pub fn base_url(&self) -> &str {
        &self.base_url
    }

    /// Fetches one market by slug.
    async fn fetch_market(&self, slug: &str) -> PredictionResult<ManifoldMarket> {
        let url = format!("{}/slug/{slug}", self.base_url);
        let response = self.client.get(url).send().await?.error_for_status()?;
        let market: ManifoldMarket = response.json().await?;
        Ok(market)
    }

    /// Fetches the venue-provided oracle price series for one feed (REQ-013).
    ///
    /// Manifold's oracle feeds (`btc-usd`, `eth-usd`, …) are the time+price
    /// series backing its price markets; bucketed at
    /// [`ORACLE_BUCKET_SECONDS`] with at most [`ORACLE_HISTORY_LIMIT`] points.
    pub async fn oracle_series(&self, feed_id: &str) -> PredictionResult<Vec<VenuePricePoint>> {
        let url = format!("{}/get-oracle-price-series", self.base_url);
        let limit = ORACLE_HISTORY_LIMIT.to_string();
        let bucket = ORACLE_BUCKET_SECONDS.to_string();
        let response = self
            .client
            .get(url)
            .query(&[
                ("feedId", feed_id),
                ("limit", limit.as_str()),
                ("bucketSeconds", bucket.as_str()),
            ])
            .send()
            .await?
            .error_for_status()?;
        let points: Vec<OraclePoint> = response.json().await?;
        Ok(points
            .into_iter()
            .filter_map(|point| {
                DateTime::from_timestamp_millis(point.ts).map(|timestamp| VenuePricePoint {
                    timestamp,
                    price: point.price,
                    provider: self.info.id.clone(),
                })
            })
            .collect())
    }
}

impl Default for ManifoldProvider {
    fn default() -> Self {
        Self::new()
    }
}

/// Converts a millisecond epoch timestamp to a UTC datetime.
fn timestamp_to_datetime(ms: Option<i64>) -> Option<DateTime<Utc>> {
    ms.and_then(DateTime::from_timestamp_millis)
}

/// Renders the optional description field as plain text when it is a string.
fn description_text(value: Option<&serde_json::Value>) -> Option<String> {
    value.and_then(|v| v.as_str()).map(str::to_string)
}

/// Derives a likelihood for markets without an explicit probability.
///
/// For perpetual/price markets the long/short pool ratio is used as a bullish
/// sentiment proxy; otherwise the probability defaults to `0.5` (neutral).
fn derive_probability(market: &ManifoldMarket) -> f64 {
    if let Some(probability) = market.probability {
        return probability.clamp(0.0, 1.0);
    }
    match (market.pool_long, market.pool_short) {
        (Some(long), Some(short)) if long + short > 0.0 => (long / (long + short)).clamp(0.0, 1.0),
        _ => 0.5,
    }
}

/// Extracts a dollar strike from a market question, e.g. "above $55k" or
/// "close above $150,000 on December 31".
///
/// Supports comma-grouped digits and a trailing `k`/`K` multiplier. Returns
/// the first plausible amount found; `None` when the question has no dollar
/// figure.
pub fn parse_strike_from_question(question: &str) -> Option<Decimal> {
    let bytes = question.as_bytes();
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] != b'$' {
            index += 1;
            continue;
        }
        let mut digits = String::new();
        let mut cursor = index + 1;
        while cursor < bytes.len() && (bytes[cursor].is_ascii_digit() || bytes[cursor] == b',') {
            if bytes[cursor] != b',' {
                digits.push(bytes[cursor] as char);
            }
            cursor += 1;
        }
        if digits.is_empty() {
            index = cursor;
            continue;
        }
        let mut value = digits.parse::<Decimal>().ok();
        if cursor < bytes.len() && (bytes[cursor] == b'k' || bytes[cursor] == b'K') {
            value = value.and_then(|v| v.checked_mul(Decimal::from(1_000)));
            cursor += 1;
        }
        if let Some(strike) = value {
            if strike > Decimal::ZERO {
                return Some(strike);
            }
        }
        index = cursor;
    }
    None
}

/// Converts a raw Manifold market into the common [`PredictionMarket`] type.
fn convert_market(market: ManifoldMarket, provider: &str) -> PredictionMarket {
    let probability = derive_probability(&market);
    let oracle_price = market.oracle_price.and_then(Decimal::from_f64_retain);
    let oracle_currency = market.oracle_price.is_some().then_some("USD".to_string());
    let strike = parse_strike_from_question(&market.question);
    PredictionMarket {
        id: market.id,
        slug: market.slug,
        question: market.question,
        description: description_text(market.description.as_ref()),
        outcome: market.outcome,
        probability,
        strike,
        volume: market.volume.unwrap_or(0.0),
        liquidity: market.liquidity.unwrap_or(0.0),
        created_time: timestamp_to_datetime(market.created_time).unwrap_or_default(),
        close_time: timestamp_to_datetime(market.close_time),
        is_resolved: market.is_resolved.unwrap_or(false),
        oracle_price,
        oracle_currency,
        url: market.url.unwrap_or_default(),
        provider: provider.to_string(),
    }
}

#[async_trait]
impl PredictionMarketProvider for ManifoldProvider {
    fn info(&self) -> &PredictionMarketInfo {
        &self.info
    }

    async fn ping(&self) -> PredictionResult<()> {
        let url = format!("{}/markets?limit=1", self.base_url);
        self.client.get(url).send().await?.error_for_status()?;
        Ok(())
    }

    async fn get_market(&self, slug: &str) -> PredictionResult<PredictionMarket> {
        let market = self.fetch_market(slug).await?;
        Ok(convert_market(market, &self.info.id))
    }

    async fn search_markets(
        &self,
        term: &str,
        limit: u32,
    ) -> PredictionResult<Vec<PredictionMarket>> {
        let url = format!("{}/search-markets", self.base_url);
        let limit_str = limit.to_string();
        let response = self
            .client
            .get(url)
            .query(&[("term", term), ("limit", limit_str.as_str())])
            .send()
            .await?
            .error_for_status()?;
        let markets: Vec<ManifoldMarket> = response.json().await?;
        Ok(markets
            .into_iter()
            .map(|market| convert_market(market, &self.info.id))
            .collect())
    }

    async fn get_probabilities(
        &self,
        market_ids: &[String],
    ) -> PredictionResult<HashMap<String, f64>> {
        let mut result = HashMap::new();
        for chunk in market_ids.chunks(MAX_PROBS_BATCH) {
            let url = format!("{}/market-probs", self.base_url);
            let mut request = self.client.get(url);
            // Manifold expects `ids[]` query parameters: a single bare `ids`
            // scalar is rejected with HTTP 400 ("Expected array, received
            // string"), while repeated `ids[]` works for one or many ids.
            let params: Vec<(&str, &str)> = chunk.iter().map(|id| ("ids[]", id.as_str())).collect();
            request = request.query(&params);
            let response = request.send().await?.error_for_status()?;
            // Response shape: {"<id>": {"prob": 0.28}, ...}
            let values: HashMap<String, ManifoldProb> = response.json().await?;
            for (id, value) in values {
                if let Some(probability) = value.prob {
                    result.insert(id, probability.clamp(0.0, 1.0));
                }
            }
        }
        Ok(result)
    }

    async fn market_history(&self, slug: &str) -> PredictionResult<Vec<VenuePricePoint>> {
        // Manifold has no per-market history endpoint; the venue-provided
        // time+price series lives in the oracle feeds backing its price
        // markets. Resolve the market's feed from its question.
        let market = self.fetch_market(slug).await?;
        match oracle_feed_id(&market.question) {
            Some(feed_id) => self.oracle_series(feed_id).await,
            None => Ok(Vec::new()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn market_json(extra: &str) -> serde_json::Value {
        serde_json::from_str(&format!(
            r#"{{
                "id": "abc123",
                "slug": "test-market",
                "question": "Will this work?",
                "probability": 0.72,
                "volume": 1234.5,
                "liquidity": 100.0,
                "createdTime": 1767225600000,
                "closeTime": 1769904000000,
                "isResolved": false,
                "url": "https://manifold.markets/test/test-market"
                {extra}
            }}"#
        ))
        .unwrap()
    }

    #[test]
    fn parses_binary_market() {
        let raw: ManifoldMarket = serde_json::from_value(market_json("")).unwrap();
        let market = convert_market(raw, "MANIFOLD");
        assert_eq!(market.id, "abc123");
        assert_eq!(market.slug, "test-market");
        assert!((market.probability - 0.72).abs() < f64::EPSILON);
        assert!((market.volume - 1234.5).abs() < f64::EPSILON);
        assert!(market.close_time.is_some());
        assert!(market.oracle_price.is_none());
        assert_eq!(market.provider, "MANIFOLD");
    }

    #[test]
    fn strike_is_parsed_from_question() {
        let raw: ManifoldMarket = serde_json::from_value(serde_json::json!({
            "id": "x", "slug": "y",
            "question": "Bitcoin above $55k before the end of 2026?"
        }))
        .unwrap();
        let market = convert_market(raw, "MANIFOLD");
        assert_eq!(market.strike, Some(rust_decimal_macros::dec!(55_000)));

        let raw: ManifoldMarket = serde_json::from_value(serde_json::json!({
            "id": "x", "slug": "y",
            "question": "Will Bitcoin close above $150,000 on December 31, 2026?"
        }))
        .unwrap();
        let market = convert_market(raw, "MANIFOLD");
        assert_eq!(market.strike, Some(rust_decimal_macros::dec!(150_000)));

        let raw: ManifoldMarket = serde_json::from_value(serde_json::json!({
            "id": "x", "slug": "y", "question": "Will it rain tomorrow?"
        }))
        .unwrap();
        let market = convert_market(raw, "MANIFOLD");
        assert!(market.strike.is_none());
    }

    #[test]
    fn parses_perp_market_with_oracle_price() {
        let raw: ManifoldMarket = serde_json::from_value(market_json(
            r#","outcomeType": "PERP", "oraclePrice": 47566.985, "poolLong": 224696.5, "poolShort": 132016.2"#,
        ))
        .unwrap();
        let market = convert_market(raw, "MANIFOLD");
        assert!(market.oracle_price.is_some());
        // Bullish proxy: long share of the pools.
        assert!(market.probability > 0.5 && market.probability < 1.0);
        assert_eq!(market.oracle_currency.as_deref(), Some("USD"));
    }

    #[test]
    fn missing_fields_get_defaults() {
        let raw: ManifoldMarket = serde_json::from_value(serde_json::json!({
            "id": "x", "slug": "y", "question": "z"
        }))
        .unwrap();
        let market = convert_market(raw, "MANIFOLD");
        assert!((market.probability - 0.5).abs() < f64::EPSILON);
        assert_eq!(market.volume, 0.0);
        assert!(!market.is_resolved);
        assert!(market.close_time.is_none());
    }

    #[test]
    fn description_only_kept_for_strings() {
        let raw: ManifoldMarket = serde_json::from_value(market_json(
            r#","description": {"type": "doc", "content": []}"#,
        ))
        .unwrap();
        assert!(description_text(raw.description.as_ref()).is_none());

        let raw: ManifoldMarket =
            serde_json::from_value(market_json(r#","description": "plain text""#)).unwrap();
        assert_eq!(
            description_text(raw.description.as_ref()).as_deref(),
            Some("plain text")
        );
    }

    #[test]
    fn provider_can_be_constructed() {
        let provider = ManifoldProvider::new();
        assert_eq!(provider.id(), "MANIFOLD");
        assert_eq!(provider.base_url(), DEFAULT_BASE_URL);
        let custom = ManifoldProvider::with_base_url("http://localhost:8080/v0");
        assert_eq!(custom.base_url(), "http://localhost:8080/v0");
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
    async fn probabilities_use_ids_array_params_and_parse_prob_objects() {
        // Records the raw query so we can assert ids arrive as `ids[]`
        // parameters: Manifold rejects a bare `ids` scalar (and comma-joined
        // values) with HTTP 400, even for a single id.
        let app = axum::Router::new().route(
            "/market-probs",
            axum::routing::get(|axum::extract::RawQuery(query): axum::extract::RawQuery| async move {
                let query = query.unwrap_or_default();
                let mut ids: Vec<String> = Vec::new();
                let mut rejected = false;
                for pair in query.split('&') {
                    // reqwest percent-encodes the brackets in `ids[]`.
                    if let Some(id) =
                        pair.strip_prefix("ids%5B%5D=").or(pair.strip_prefix("ids[]="))
                    {
                        ids.push(id.to_string());
                    } else if pair.starts_with("ids=") {
                        rejected = true;
                    }
                }
                if rejected || ids.iter().any(|id| id.contains(',')) {
                    return (
                        axum::http::StatusCode::BAD_REQUEST,
                        [(axum::http::header::CONTENT_TYPE, "application/json")],
                        r#"{"message":"Error validating request.","details":[{"field":"ids","error":"Expected array, received string"}]}"#
                            .to_string(),
                    );
                }
                let mut body = String::from("{");
                for (index, id) in ids.iter().enumerate() {
                    if index > 0 {
                        body.push(',');
                    }
                    body.push('"');
                    body.push_str(id);
                    body.push_str("\":{\"prob\":0.28}");
                }
                body.push('}');
                (
                    axum::http::StatusCode::OK,
                    [(axum::http::header::CONTENT_TYPE, "application/json")],
                    body,
                )
            }),
        );
        let base_url = spawn_fixture(app).await;
        let provider = ManifoldProvider::with_base_url(base_url);

        let ids = vec!["9lOnq0ANlR".to_string(), "0Nh2qNNuNR".to_string()];
        let probs = provider.get_probabilities(&ids).await.unwrap();
        assert_eq!(probs.len(), 2);
        assert!((probs["9lOnq0ANlR"] - 0.28).abs() < f64::EPSILON);
        assert!((probs["0Nh2qNNuNR"] - 0.28).abs() < f64::EPSILON);

        // A single id must work too (a bare scalar is a 400 on the real API).
        let single = provider
            .get_probabilities(&["9lOnq0ANlR".to_string()])
            .await
            .unwrap();
        assert_eq!(single.len(), 1);
        assert!((single["9lOnq0ANlR"] - 0.28).abs() < f64::EPSILON);
    }

    #[tokio::test]
    async fn probabilities_skip_null_entries() {
        let app = axum::Router::new().route(
            "/market-probs",
            axum::routing::get(|| async move {
                axum::Json(serde_json::json!({"perp-id": {"prob": null}, "bin-id": {"prob": 0.4}}))
            }),
        );
        let base_url = spawn_fixture(app).await;
        let provider = ManifoldProvider::with_base_url(base_url);

        let ids = vec!["perp-id".to_string(), "bin-id".to_string()];
        let probs = provider.get_probabilities(&ids).await.unwrap();
        assert_eq!(probs.len(), 1);
        assert!(probs.contains_key("bin-id"));
    }

    #[tokio::test]
    async fn probabilities_propagate_http_errors() {
        let app = axum::Router::new().route(
            "/market-probs",
            axum::routing::get(|| async move {
                (
                    axum::http::StatusCode::BAD_REQUEST,
                    "Expected array, received string",
                )
            }),
        );
        let base_url = spawn_fixture(app).await;
        let provider = ManifoldProvider::with_base_url(base_url);

        let ids = vec!["a,b".to_string()];
        let error = provider.get_probabilities(&ids).await.unwrap_err();
        assert!(matches!(error, super::super::PredictionError::Http(_)));
    }

    #[tokio::test]
    async fn market_lookup_by_slug() {
        let app = axum::Router::new().route(
            "/slug/{slug}",
            axum::routing::get(|_slug: String| async move { axum::Json(market_json("")) }),
        );
        let base_url = spawn_fixture(app).await;
        let provider = ManifoldProvider::with_base_url(base_url);

        let market = provider.get_market("test-market").await.unwrap();
        assert_eq!(market.id, "abc123");
        assert!((market.probability - 0.72).abs() < f64::EPSILON);
    }

    #[tokio::test]
    async fn search_returns_market_list() {
        let app = axum::Router::new().route(
            "/search-markets",
            axum::routing::get(|| async move {
                axum::Json(serde_json::json!([
                    market_json(""),
                    market_json(r#","probability": 0.1"#)
                ]))
            }),
        );
        let base_url = spawn_fixture(app).await;
        let provider = ManifoldProvider::with_base_url(base_url);

        let markets = provider.search_markets("bitcoin", 10).await.unwrap();
        assert_eq!(markets.len(), 2);
    }
}
