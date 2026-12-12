//! Manifold prediction-market provider.
//!
//! Talks to the public Manifold REST API (`https://api.manifold.markets/v0`)
//! without authentication. Verified endpoints:
//!
//! - `GET /markets?limit=N` — recently updated markets (used for `ping`)
//! - `GET /slug/{slug}` — a single market by slug
//! - `GET /search-markets?term=&limit=` — free-text market search
//! - `GET /market-probs?ids=a,b,c` — batch probabilities (max 100 ids)
//!
//! Price/perpetual markets (`outcomeType: "PERP"`) expose an `oraclePrice`
//! and long/short pools but no `probability`; for those we derive a bullish
//! likelihood proxy from the pool ratio so the chart still has an opacity
//! value to render.

use std::collections::HashMap;

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use rust_decimal::Decimal;
use serde::Deserialize;

use super::{PredictionMarket, PredictionMarketInfo, PredictionMarketProvider, PredictionResult};

/// Default base URL of the Manifold public API.
pub const DEFAULT_BASE_URL: &str = "https://api.manifold.markets/v0";

/// Maximum number of market ids per `market-probs` request.
const MAX_PROBS_BATCH: usize = 100;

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

/// Converts a raw Manifold market into the common [`PredictionMarket`] type.
fn convert_market(market: ManifoldMarket, provider: &str) -> PredictionMarket {
    let probability = derive_probability(&market);
    let oracle_price = market.oracle_price.and_then(Decimal::from_f64_retain);
    let oracle_currency = market.oracle_price.is_some().then_some("USD".to_string());
    PredictionMarket {
        id: market.id,
        slug: market.slug,
        question: market.question,
        description: description_text(market.description.as_ref()),
        outcome: market.outcome,
        probability,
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
            let ids = chunk.join(",");
            let response = self
                .client
                .get(url)
                .query(&[("ids", ids)])
                .send()
                .await?
                .error_for_status()?;
            let values: HashMap<String, serde_json::Value> = response.json().await?;
            for (id, value) in values {
                if let Some(probability) = value.as_f64() {
                    result.insert(id, probability.clamp(0.0, 1.0));
                }
            }
        }
        Ok(result)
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
}
