//! Binance public market-data provider (live prices for R5).
//!
//! Uses Binance's unauthenticated public REST endpoints:
//!
//! - `GET /api/v3/time` — server time (used for `ping`)
//! - `GET /api/v3/ticker/24hr?symbol=BTCUSDT` — one ticker
//! - `GET /api/v3/ticker/24hr?symbols=["BTCUSDT","ETHUSDT"]` — batch tickers
//!
//! Numeric fields are returned as strings by the API and parsed here. Only
//! market data is fetched; no keys, no order execution — the bot keeps
//! trading on the simulated exchange while prices come from the live feed.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use super::{PredictionError, PredictionMarketInfo, PredictionResult};

/// Default base URL of the Binance public API.
pub const DEFAULT_BASE_URL: &str = "https://api.binance.com";

/// A live 24-hour ticker for one symbol.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LiveTicker {
    /// Symbol as tracked by the bot (e.g., "BTC-USD").
    pub symbol: String,
    /// Last traded price.
    pub last_price: f64,
    /// 24-hour high price.
    pub high_24h: f64,
    /// 24-hour low price.
    pub low_24h: f64,
    /// 24-hour traded volume in base asset.
    pub volume: f64,
    /// When the ticker was fetched.
    pub fetched_at: DateTime<Utc>,
}

/// Raw `24hr` ticker payload; Binance encodes numbers as strings.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawTicker {
    symbol: String,
    #[serde(rename = "lastPrice")]
    last_price: String,
    #[serde(rename = "highPrice")]
    high_price: String,
    #[serde(rename = "lowPrice")]
    low_price: String,
    #[serde(rename = "volume")]
    volume: String,
}

impl RawTicker {
    fn into_ticker(
        self,
        symbol: String,
        fetched_at: DateTime<Utc>,
    ) -> PredictionResult<LiveTicker> {
        let parse = |value: &str| {
            value
                .parse::<f64>()
                .map_err(|e| PredictionError::Provider(format!("invalid numeric field: {e}")))
        };
        Ok(LiveTicker {
            symbol,
            last_price: parse(&self.last_price)?,
            high_24h: parse(&self.high_price)?,
            low_24h: parse(&self.low_price)?,
            volume: parse(&self.volume)?,
            fetched_at,
        })
    }
}

/// Maps a tracked symbol ("BTC-USD") to a Binance symbol ("BTCUSDT").
///
/// The quote currency is assumed to be USDT for crypto pairs; symbols
/// without a dash get "USDT" appended.
#[must_use]
pub fn binance_symbol(symbol: &str) -> String {
    let base = symbol.split('-').next().unwrap_or(symbol);
    format!("{base}USDT")
}

/// Public Binance market-data provider (read-only, no authentication).
#[derive(Debug, Clone)]
pub struct BinancePriceProvider {
    info: PredictionMarketInfo,
    client: reqwest::Client,
    base_url: String,
}

impl BinancePriceProvider {
    /// Provider metadata for this data source.
    #[must_use]
    pub fn info(&self) -> &PredictionMarketInfo {
        &self.info
    }
    /// Creates a provider pointed at the public Binance API.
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
                "BINANCE",
                "Binance Public Market Data",
                "https://binance.com",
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

    /// Tests the connection using the unauthenticated server-time endpoint.
    pub async fn ping(&self) -> PredictionResult<()> {
        let url = format!("{}/api/v3/time", self.base_url);
        self.client.get(url).send().await?.error_for_status()?;
        Ok(())
    }

    /// Fetches one ticker for a tracked symbol.
    pub async fn ticker(&self, symbol: &str) -> PredictionResult<LiveTicker> {
        let url = format!("{}/api/v3/ticker/24hr", self.base_url);
        let response = self
            .client
            .get(url)
            .query(&[("symbol", binance_symbol(symbol))])
            .send()
            .await?
            .error_for_status()?;
        let raw: RawTicker = response.json().await?;
        raw.into_ticker(symbol.to_string(), Utc::now())
    }

    /// Fetches tickers for several tracked symbols in one request.
    pub async fn tickers(&self, symbols: &[String]) -> PredictionResult<Vec<LiveTicker>> {
        if symbols.is_empty() {
            return Ok(Vec::new());
        }
        let url = format!("{}/api/v3/ticker/24hr", self.base_url);
        let binance_names: Vec<String> = symbols.iter().map(|s| binance_symbol(s)).collect();
        let symbols_param = serde_json::to_string(&binance_names)
            .map_err(|e| PredictionError::Provider(format!("failed to encode symbols: {e}")))?;
        let response = self
            .client
            .get(url)
            .query(&[("symbols", symbols_param.as_str())])
            .send()
            .await?
            .error_for_status()?;
        let raws: Vec<RawTicker> = response.json().await?;
        let fetched_at = Utc::now();
        raws.into_iter()
            .map(|raw| {
                let symbol = binance_names
                    .iter()
                    .position(|name| *name == raw.symbol)
                    .and_then(|index| symbols.get(index))
                    .cloned()
                    .unwrap_or_else(|| raw.symbol.clone());
                raw.into_ticker(symbol, fetched_at)
            })
            .collect()
    }
}

impl Default for BinancePriceProvider {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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

    fn ticker_json(symbol: &str) -> serde_json::Value {
        serde_json::json!({
            "symbol": symbol,
            "priceChange": "123.45",
            "lastPrice": "99338.02",
            "highPrice": "100500.00",
            "lowPrice": "98000.10",
            "volume": "1234.567",
        })
    }

    #[test]
    fn maps_tracked_symbols_to_binance_symbols() {
        assert_eq!(binance_symbol("BTC-USD"), "BTCUSDT");
        assert_eq!(binance_symbol("ETH-USD"), "ETHUSDT");
        assert_eq!(binance_symbol("BTC"), "BTCUSDT");
    }

    #[tokio::test]
    async fn ticker_parses_single_object() {
        let app = axum::Router::new().route(
            "/api/v3/ticker/24hr",
            axum::routing::get(|| async move { axum::Json(ticker_json("BTCUSDT")) }),
        );
        let base_url = spawn_fixture(app).await;
        let provider = BinancePriceProvider::with_base_url(base_url);

        let ticker = provider.ticker("BTC-USD").await.unwrap();
        assert_eq!(ticker.symbol, "BTC-USD");
        assert!((ticker.last_price - 99338.02).abs() < 1e-9);
        assert!((ticker.high_24h - 100500.0).abs() < 1e-9);
        assert!((ticker.low_24h - 98000.1).abs() < 1e-9);
        assert!((ticker.volume - 1234.567).abs() < 1e-9);
    }

    #[tokio::test]
    async fn tickers_batch_maps_back_to_tracked_symbols() {
        let app = axum::Router::new().route(
            "/api/v3/ticker/24hr",
            axum::routing::get(
                |axum::extract::RawQuery(query): axum::extract::RawQuery| async move {
                    let query = query.unwrap_or_default();
                    // Batch requests carry symbols=["BTCUSDT","ETHUSDT"].
                    if query.contains("symbols=") {
                        return axum::Json(serde_json::json!([
                            ticker_json("BTCUSDT"),
                            ticker_json("ETHUSDT")
                        ]));
                    }
                    axum::Json(ticker_json("BTCUSDT"))
                },
            ),
        );
        let base_url = spawn_fixture(app).await;
        let provider = BinancePriceProvider::with_base_url(base_url);

        let symbols = vec!["BTC-USD".to_string(), "ETH-USD".to_string()];
        let tickers = provider.tickers(&symbols).await.unwrap();
        assert_eq!(tickers.len(), 2);
        assert_eq!(tickers[0].symbol, "BTC-USD");
        assert_eq!(tickers[1].symbol, "ETH-USD");
    }

    #[tokio::test]
    async fn empty_batch_short_circuits() {
        let provider = BinancePriceProvider::with_base_url("http://127.0.0.1:1");
        let tickers = provider.tickers(&[]).await.unwrap();
        assert_eq!(tickers.len(), 0);
    }

    #[tokio::test]
    async fn ping_hits_server_time() {
        let app = axum::Router::new().route(
            "/api/v3/time",
            axum::routing::get(|| async move {
                axum::Json(serde_json::json!({"serverTime": 1767225600000_i64}))
            }),
        );
        let base_url = spawn_fixture(app).await;
        let provider = BinancePriceProvider::with_base_url(base_url);
        provider.ping().await.unwrap();
    }

    #[tokio::test]
    async fn http_errors_propagate() {
        let app = axum::Router::new().route(
            "/api/v3/ticker/24hr",
            axum::routing::get(|| async move {
                (
                    axum::http::StatusCode::BAD_REQUEST,
                    r#"{"code":-1121,"msg":"Invalid symbol."}"#,
                )
            }),
        );
        let base_url = spawn_fixture(app).await;
        let provider = BinancePriceProvider::with_base_url(base_url);
        let error = provider.ticker("NOPE-USD").await.unwrap_err();
        assert!(matches!(error, PredictionError::Http(_)));
    }
}
