//! Shared state for the monitoring web view.
//!
//! [`MonitoringState`] is the single source of truth served by the HTTP API:
//! latest exchange prices plus a price time series, prediction-market
//! snapshots (history per symbol), derived likelihood bands (the chart
//! stripes), and the bot's planned orders.

use std::collections::HashMap;

use chrono::{DateTime, Utc};
use serde::Serialize;
use tokio::sync::RwLock;

use crate::domain::{Money, PlannedOrders};
use crate::exchange::MarketData;
use crate::prediction::{LikelihoodBand, PredictionSnapshot};

/// Maximum number of prediction snapshots kept per symbol.
const MAX_SNAPSHOTS_PER_SYMBOL: usize = 500;

/// Maximum number of price points kept per symbol.
const MAX_PRICE_POINTS_PER_SYMBOL: usize = 1000;

/// Maximum number of band history entries kept per symbol.
const MAX_BAND_ENTRIES_PER_SYMBOL: usize = 500;

/// A price point captured from an exchange.
#[derive(Debug, Clone, Serialize)]
pub struct PricePoint {
    /// Trading symbol.
    pub symbol: String,
    /// Last traded price.
    pub last_price: Money,
    /// Best bid price, if available.
    pub bid: Option<Money>,
    /// Best ask price, if available.
    pub ask: Option<Money>,
    /// 24-hour high, if available.
    pub high_24h: Option<Money>,
    /// 24-hour low, if available.
    pub low_24h: Option<Money>,
    /// When the price was captured.
    pub updated_at: DateTime<Utc>,
}

impl PricePoint {
    /// Builds a price point from exchange market data.
    #[must_use]
    pub fn from_market_data(data: &MarketData) -> Self {
        Self {
            symbol: data.symbol.clone(),
            last_price: data.last_price.clone(),
            bid: data.bid.clone(),
            ask: data.ask.clone(),
            high_24h: data.high_24h.clone(),
            low_24h: data.low_24h.clone(),
            updated_at: data.timestamp,
        }
    }
}

/// One likelihood-band snapshot at a point in time (a chart stripe column).
#[derive(Debug, Clone, Serialize)]
pub struct BandHistoryEntry {
    /// When the bands were derived.
    pub captured_at: DateTime<Utc>,
    /// The bands derived at that moment.
    pub bands: Vec<LikelihoodBand>,
}

/// Shared monitoring state guarded by async locks.
#[derive(Debug, Default)]
pub struct MonitoringState {
    prices: RwLock<HashMap<String, PricePoint>>,
    history: RwLock<HashMap<String, Vec<PricePoint>>>,
    predictions: RwLock<HashMap<String, Vec<PredictionSnapshot>>>,
    bands: RwLock<HashMap<String, Vec<LikelihoodBand>>>,
    band_history: RwLock<HashMap<String, Vec<BandHistoryEntry>>>,
    orders: RwLock<PlannedOrders>,
    updated_at: RwLock<Option<DateTime<Utc>>>,
}

impl MonitoringState {
    /// Creates an empty monitoring state.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Marks the state as refreshed at the current time.
    pub async fn touch(&self) {
        self.touch_at(Utc::now()).await;
    }

    /// Marks the state as refreshed at a specific time.
    ///
    /// Like [`Self::touch`], but lets callers stamp a deterministic time
    /// (used by the demo data generator).
    pub async fn touch_at(&self, time: DateTime<Utc>) {
        *self.updated_at.write().await = Some(time);
    }

    /// Records a price point: updates the latest price and appends to the
    /// per-symbol time series.
    pub async fn record_price(&self, point: PricePoint) {
        self.prices
            .write()
            .await
            .insert(point.symbol.clone(), point.clone());
        let mut series = self.history.write().await;
        let points = series.entry(point.symbol.clone()).or_default();
        points.push(point);
        if points.len() > MAX_PRICE_POINTS_PER_SYMBOL {
            let overflow = points.len() - MAX_PRICE_POINTS_PER_SYMBOL;
            points.drain(0..overflow);
        }
        self.touch().await;
    }

    /// Appends a prediction snapshot, keeping the most recent history.
    pub async fn push_prediction(&self, snapshot: PredictionSnapshot) {
        let mut predictions = self.predictions.write().await;
        let history = predictions.entry(snapshot.symbol.clone()).or_default();
        history.push(snapshot);
        if history.len() > MAX_SNAPSHOTS_PER_SYMBOL {
            let overflow = history.len() - MAX_SNAPSHOTS_PER_SYMBOL;
            history.drain(0..overflow);
        }
        self.touch().await;
    }

    /// Records likelihood bands for a symbol: stores the latest bands and
    /// appends them to the band history used for the chart stripes.
    pub async fn record_bands(&self, symbol: &str, bands: Vec<LikelihoodBand>) {
        self.record_bands_at(symbol, bands, Utc::now()).await;
    }

    /// Records likelihood bands captured at a specific time.
    ///
    /// Like [`Self::record_bands`], but lets callers backfill historical
    /// stripe columns (used by the deterministic demo generator).
    pub async fn record_bands_at(
        &self,
        symbol: &str,
        bands: Vec<LikelihoodBand>,
        captured_at: DateTime<Utc>,
    ) {
        if bands.is_empty() {
            return;
        }
        self.bands
            .write()
            .await
            .insert(symbol.to_string(), bands.clone());
        let mut band_history = self.band_history.write().await;
        let entries = band_history.entry(symbol.to_string()).or_default();
        entries.push(BandHistoryEntry { captured_at, bands });
        if entries.len() > MAX_BAND_ENTRIES_PER_SYMBOL {
            let overflow = entries.len() - MAX_BAND_ENTRIES_PER_SYMBOL;
            entries.drain(0..overflow);
        }
    }

    /// Stores the bot's planned orders.
    pub async fn set_orders(&self, orders: PlannedOrders) {
        *self.orders.write().await = orders;
        self.touch().await;
    }

    /// Returns all latest price points, sorted by symbol.
    pub async fn prices(&self) -> Vec<PricePoint> {
        let prices = self.prices.read().await;
        let mut points: Vec<PricePoint> = prices.values().cloned().collect();
        points.sort_by(|a, b| a.symbol.cmp(&b.symbol));
        points
    }

    /// Returns the price time series for one symbol.
    pub async fn price_history(&self, symbol: &str) -> Vec<PricePoint> {
        self.history
            .read()
            .await
            .get(symbol)
            .cloned()
            .unwrap_or_default()
    }

    /// Returns the price time series for all symbols.
    pub async fn all_price_history(&self) -> HashMap<String, Vec<PricePoint>> {
        self.history.read().await.clone()
    }

    /// Returns prediction snapshot history grouped by symbol.
    pub async fn predictions(&self) -> HashMap<String, Vec<PredictionSnapshot>> {
        self.predictions.read().await.clone()
    }

    /// Returns the latest likelihood bands grouped by symbol.
    pub async fn bands(&self) -> HashMap<String, Vec<LikelihoodBand>> {
        self.bands.read().await.clone()
    }

    /// Returns band history grouped by symbol (chart stripe columns).
    pub async fn band_history(&self) -> HashMap<String, Vec<BandHistoryEntry>> {
        self.band_history.read().await.clone()
    }

    /// Returns the planned orders.
    pub async fn orders(&self) -> PlannedOrders {
        self.orders.read().await.clone()
    }

    /// Returns when the state was last refreshed.
    pub async fn updated_at(&self) -> Option<DateTime<Utc>> {
        *self.updated_at.read().await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rust_decimal_macros::dec;

    fn price_point(symbol: &str, price: i64) -> PricePoint {
        PricePoint {
            symbol: symbol.to_string(),
            last_price: Money::new(rust_decimal::Decimal::from(price), "USD"),
            bid: None,
            ask: None,
            high_24h: None,
            low_24h: None,
            updated_at: Utc::now(),
        }
    }

    fn snapshot(symbol: &str, probability: f64) -> PredictionSnapshot {
        PredictionSnapshot {
            market_id: format!("id-{symbol}-{probability}"),
            slug: symbol.to_lowercase(),
            symbol: symbol.to_string(),
            probability,
            oracle_price: None,
            volume: 0.0,
            captured_at: Utc::now(),
        }
    }

    #[tokio::test]
    async fn prices_are_stored_and_listed() {
        let state = MonitoringState::new();
        state.record_price(price_point("BTC-USD", 50_000)).await;
        state.record_price(price_point("AAPL", 150)).await;
        // Overwrite updates the latest price in place.
        state.record_price(price_point("BTC-USD", 51_000)).await;

        let prices = state.prices().await;
        assert_eq!(prices.len(), 2);
        assert_eq!(prices[0].symbol, "AAPL");
        assert_eq!(prices[1].last_price.amount(), dec!(51_000));

        let history = state.price_history("BTC-USD").await;
        assert_eq!(history.len(), 2);
        assert!(state.updated_at().await.is_some());
    }

    #[tokio::test]
    async fn prediction_history_is_capped() {
        let state = MonitoringState::new();
        let limit = u32::try_from(MAX_SNAPSHOTS_PER_SYMBOL + 10).unwrap_or_default();
        for i in 0..limit {
            state
                .push_prediction(snapshot("BTC-USD", f64::from(i % 10)))
                .await;
        }
        let history = state.predictions().await;
        assert_eq!(history["BTC-USD"].len(), MAX_SNAPSHOTS_PER_SYMBOL);
    }

    #[tokio::test]
    async fn band_history_records_entries() {
        let state = MonitoringState::new();
        let bands = vec![LikelihoodBand {
            low: 49_000.0,
            high: 51_000.0,
            probability: 0.6,
            samples: 3,
        }];
        state.record_bands("BTC-USD", bands.clone()).await;
        state.record_bands("BTC-USD", bands).await;
        // Empty bands are ignored.
        state.record_bands("ETH-USD", Vec::new()).await;

        let latest = state.bands().await;
        assert_eq!(latest["BTC-USD"].len(), 1);
        let history = state.band_history().await;
        assert_eq!(history["BTC-USD"].len(), 2);
        assert!(!history.contains_key("ETH-USD"));
    }

    #[tokio::test]
    async fn orders_are_served() {
        let state = MonitoringState::new();
        state.set_orders(PlannedOrders::new()).await;
        assert_eq!(state.orders().await.total_count(), 0);
    }
}
