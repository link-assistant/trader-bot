//! Shared state for the monitoring web view.
//!
//! [`MonitoringState`] is the single source of truth served by the HTTP API:
//! latest exchange prices plus a price time series, prediction-market
//! snapshots (history per symbol), derived likelihood bands (the chart
//! stripes) and price-range distributions (R4 overlays), the bot's planned
//! orders, and the bot-monitoring view (R6): wallet, positions, and the
//! orders the bot actually placed. Per-feed connectivity and staleness are
//! tracked for the health/metrics endpoints.
//!
//! All timestamps entering the state are truncated to millisecond precision:
//! chrono serializes `DateTime<Utc>` with nanoseconds, which some browsers
//! (notably Safari) cannot parse.

use std::collections::HashMap;

use chrono::{DateTime, Utc};
use rust_decimal::prelude::ToPrimitive;
use serde::Serialize;
use tokio::sync::RwLock;

use crate::domain::{
    Money, Order, OrderDirection, OrderStatus, OrderType, PlannedOrders, Position, Wallet,
};
use crate::exchange::MarketData;
use crate::prediction::{LikelihoodBand, PredictionSnapshot, RangeDistribution, VenuePricePoint};

/// Maximum number of prediction snapshots kept per symbol.
const MAX_SNAPSHOTS_PER_SYMBOL: usize = 500;

/// Maximum number of price points kept per symbol.
const MAX_PRICE_POINTS_PER_SYMBOL: usize = 1000;

/// Maximum number of band history entries kept per symbol.
const MAX_BAND_ENTRIES_PER_SYMBOL: usize = 500;

/// Maximum number of venue-provided history points kept per symbol (REQ-013).
const MAX_VENUE_POINTS_PER_SYMBOL: usize = 1000;

/// Maximum number of placed orders kept for the bot-monitoring view.
const MAX_TRADES: usize = 200;

/// Maximum number of strategy decisions kept (REQ-023).
const MAX_DECISIONS: usize = 200;

/// Truncates a timestamp to millisecond precision (Safari-safe serialization).
fn to_millis(time: DateTime<Utc>) -> DateTime<Utc> {
    DateTime::from_timestamp_millis(time.timestamp_millis()).unwrap_or(time)
}

/// Converts a [`Money`] amount to an f64 for the web payload.
fn money_to_f64(money: &Money) -> f64 {
    money.amount().to_f64().unwrap_or(0.0)
}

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
            updated_at: to_millis(data.timestamp),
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

/// Wallet snapshot for the bot-monitoring view (R6).
#[derive(Debug, Clone, Serialize)]
pub struct WalletSnapshot {
    /// Base currency of the wallet.
    pub base_currency: String,
    /// Cash balance in the base currency.
    pub cash: f64,
    /// Total portfolio value (cash + positions).
    pub total_value: f64,
    /// Cash as a percentage of the total value.
    pub cash_percentage: f64,
    /// Number of open positions.
    pub position_count: usize,
    /// When the wallet was captured.
    pub updated_at: DateTime<Utc>,
}

impl WalletSnapshot {
    /// Builds a snapshot from a wallet.
    #[must_use]
    pub fn from_wallet(wallet: &Wallet, updated_at: DateTime<Utc>) -> Self {
        Self {
            base_currency: wallet.base_currency().to_string(),
            cash: money_to_f64(wallet.cash()),
            total_value: money_to_f64(&wallet.total_value()),
            cash_percentage: wallet.cash_percentage().to_f64().unwrap_or(0.0),
            position_count: wallet.position_count(),
            updated_at: to_millis(updated_at),
        }
    }
}

/// Position snapshot for the bot-monitoring view (R6).
#[derive(Debug, Clone, Serialize)]
pub struct PositionSnapshot {
    /// Trading symbol.
    pub symbol: String,
    /// Exchange holding the position.
    pub exchange: String,
    /// Quantity held.
    pub quantity: f64,
    /// Average cost per unit, if known.
    pub average_cost: Option<f64>,
    /// Current price per unit.
    pub current_price: f64,
    /// Market value of the position.
    pub market_value: f64,
    /// Unrealized profit/loss, if the average cost is known.
    pub unrealized_pnl: Option<f64>,
    /// When the position was captured.
    pub updated_at: DateTime<Utc>,
}

impl PositionSnapshot {
    /// Builds a snapshot from a position.
    #[must_use]
    pub fn from_position(position: &Position, updated_at: DateTime<Utc>) -> Self {
        Self {
            symbol: position.symbol().to_string(),
            exchange: position.exchange().to_string(),
            quantity: position.quantity().to_f64().unwrap_or(0.0),
            average_cost: position.average_cost().map(money_to_f64),
            current_price: money_to_f64(position.current_price()),
            market_value: money_to_f64(&position.market_value()),
            unrealized_pnl: position.unrealized_pnl().map(|pnl| money_to_f64(&pnl)),
            updated_at: to_millis(updated_at),
        }
    }
}

/// Order snapshot: an order the bot actually placed (R6).
#[derive(Debug, Clone, Serialize)]
pub struct OrderSnapshot {
    /// Client-side order id.
    pub id: String,
    /// Trading symbol.
    pub symbol: String,
    /// Exchange the order was placed on.
    pub exchange: String,
    /// Buy or sell.
    pub direction: OrderDirection,
    /// Order type (market/limit/...).
    pub order_type: OrderType,
    /// Quantity requested, in lots.
    pub quantity_lots: u32,
    /// Quantity filled so far, in lots.
    pub filled_lots: u32,
    /// Current status (pending/submitted/filled/...).
    pub status: OrderStatus,
    /// Average fill price, if any fills occurred.
    pub average_fill_price: Option<f64>,
    /// When the order was created.
    pub created_at: DateTime<Utc>,
    /// When the order was last updated.
    pub updated_at: DateTime<Utc>,
}

impl OrderSnapshot {
    /// Builds a snapshot from a domain order.
    #[must_use]
    pub fn from_order(order: &Order) -> Self {
        Self {
            id: order.id().to_string(),
            symbol: order.symbol().to_string(),
            exchange: order.exchange().to_string(),
            direction: order.direction(),
            order_type: order.order_type(),
            quantity_lots: order.quantity_lots(),
            filled_lots: order.filled_lots(),
            status: order.status(),
            average_fill_price: order.average_fill_price().map(money_to_f64),
            created_at: to_millis(order.created_at()),
            updated_at: to_millis(order.updated_at()),
        }
    }
}

/// Connectivity and staleness for one data feed.
#[derive(Debug, Clone, Serialize)]
pub struct FeedHealth {
    /// Feed identifier (e.g., "exchange", "predictions").
    pub feed: String,
    /// Whether the most recent attempt succeeded.
    pub up: bool,
    /// Number of successful updates.
    pub updates: u64,
    /// Number of failed attempts.
    pub failures: u64,
    /// When the feed last succeeded.
    pub last_success: Option<DateTime<Utc>>,
    /// When the feed was last attempted (success or failure).
    pub last_attempt: Option<DateTime<Utc>>,
    /// Error message of the most recent failure.
    pub last_error: Option<String>,
}

/// A recorded strategy decision (REQ-023): one rebalance action with the
/// reason it was taken, surfaced in the bot-monitoring view.
#[derive(Debug, Clone, Serialize)]
pub struct DecisionSnapshot {
    /// Trading symbol the decision acts on.
    pub symbol: String,
    /// Exchange the decision trades on.
    pub exchange: String,
    /// Buy or sell.
    pub direction: OrderDirection,
    /// Number of lots the decision trades.
    pub lots: u32,
    /// Why the decision was taken (allocation drift, priority, ...).
    pub reason: String,
    /// When the decision was recorded.
    pub decided_at: DateTime<Utc>,
}

/// Shared monitoring state guarded by async locks.
#[derive(Debug, Default)]
pub struct MonitoringState {
    prices: RwLock<HashMap<String, PricePoint>>,
    history: RwLock<HashMap<String, Vec<PricePoint>>>,
    predictions: RwLock<HashMap<String, Vec<PredictionSnapshot>>>,
    bands: RwLock<HashMap<String, Vec<LikelihoodBand>>>,
    band_history: RwLock<HashMap<String, Vec<BandHistoryEntry>>>,
    ranges: RwLock<HashMap<String, RangeDistribution>>,
    orders: RwLock<PlannedOrders>,
    wallet: RwLock<Option<WalletSnapshot>>,
    positions: RwLock<Vec<PositionSnapshot>>,
    trades: RwLock<Vec<OrderSnapshot>>,
    feed_health: RwLock<HashMap<String, FeedHealth>>,
    refresh_count: RwLock<u64>,
    updated_at: RwLock<Option<DateTime<Utc>>>,
    /// Prediction venues behind the data feeds (REQ-018).
    venues: RwLock<Vec<String>>,
    /// Venue-provided time+price history per symbol (REQ-013).
    venue_history: RwLock<HashMap<String, Vec<VenuePricePoint>>>,
    /// Strategy decision log (REQ-023).
    decisions: RwLock<Vec<DecisionSnapshot>>,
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
        *self.updated_at.write().await = Some(to_millis(time));
    }

    /// Records a price point: updates the latest price and upserts it into
    /// the per-symbol time series.
    ///
    /// A point whose timestamp matches an existing one replaces it instead of
    /// appending: one refresh cycle can record the same symbol twice at the
    /// same millisecond (live tickers and exchange market data share the
    /// refresh timestamp), and duplicate timestamps break the chart's time
    /// scale (lightweight-charts throws "Value is null").
    pub async fn record_price(&self, mut point: PricePoint) {
        point.updated_at = to_millis(point.updated_at);
        self.prices
            .write()
            .await
            .insert(point.symbol.clone(), point.clone());
        let mut series = self.history.write().await;
        let points = series.entry(point.symbol.clone()).or_default();
        if let Some(index) = points
            .iter()
            .position(|existing| existing.updated_at == point.updated_at)
        {
            points[index] = point;
        } else {
            points.push(point);
            if points.len() > MAX_PRICE_POINTS_PER_SYMBOL {
                let overflow = points.len() - MAX_PRICE_POINTS_PER_SYMBOL;
                points.drain(0..overflow);
            }
        }
        self.touch().await;
    }

    /// Appends a prediction snapshot, keeping the most recent history.
    pub async fn push_prediction(&self, mut snapshot: PredictionSnapshot) {
        snapshot.captured_at = to_millis(snapshot.captured_at);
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
        entries.push(BandHistoryEntry {
            captured_at: to_millis(captured_at),
            bands,
        });
        if entries.len() > MAX_BAND_ENTRIES_PER_SYMBOL {
            let overflow = entries.len() - MAX_BAND_ENTRIES_PER_SYMBOL;
            entries.drain(0..overflow);
        }
    }

    /// Records the latest price-range distribution for a symbol (R4).
    pub async fn record_range(&self, distribution: RangeDistribution) {
        self.ranges
            .write()
            .await
            .insert(distribution.symbol.clone(), distribution);
    }

    /// Stores the bot's planned orders.
    pub async fn set_orders(&self, orders: PlannedOrders) {
        *self.orders.write().await = orders;
        self.touch().await;
    }

    /// Stores the wallet snapshot (R6).
    pub async fn set_wallet(&self, wallet: WalletSnapshot) {
        *self.wallet.write().await = Some(wallet);
    }

    /// Stores the position snapshots (R6).
    pub async fn set_positions(&self, positions: Vec<PositionSnapshot>) {
        *self.positions.write().await = positions;
    }

    /// Stores the placed-order snapshots (R6), keeping the most recent.
    pub async fn set_trades(&self, mut trades: Vec<OrderSnapshot>) {
        if trades.len() > MAX_TRADES {
            let overflow = trades.len() - MAX_TRADES;
            trades.drain(0..overflow);
        }
        *self.trades.write().await = trades;
    }

    /// Records a successful feed update.
    pub async fn record_feed_success(&self, feed: &str, at: DateTime<Utc>) {
        let mut health = self.feed_health.write().await;
        let entry = health
            .entry(feed.to_string())
            .or_insert_with(|| FeedHealth {
                feed: feed.to_string(),
                up: false,
                updates: 0,
                failures: 0,
                last_success: None,
                last_attempt: None,
                last_error: None,
            });
        entry.up = true;
        entry.updates = entry.updates.saturating_add(1);
        entry.last_success = Some(to_millis(at));
        entry.last_attempt = Some(to_millis(at));
        entry.last_error = None;
    }

    /// Records a failed feed attempt.
    pub async fn record_feed_failure(&self, feed: &str, error: &str, at: DateTime<Utc>) {
        let mut health = self.feed_health.write().await;
        let entry = health
            .entry(feed.to_string())
            .or_insert_with(|| FeedHealth {
                feed: feed.to_string(),
                up: false,
                updates: 0,
                failures: 0,
                last_success: None,
                last_attempt: None,
                last_error: None,
            });
        entry.up = false;
        entry.failures = entry.failures.saturating_add(1);
        entry.last_error = Some(error.to_string());
        entry.last_attempt = Some(to_millis(at));
    }

    /// Counts one completed refresh cycle.
    pub async fn record_refresh(&self) {
        let mut count = self.refresh_count.write().await;
        *count = count.saturating_add(1);
    }

    /// Returns all latest price points, sorted by symbol.
    #[must_use]
    pub async fn prices(&self) -> Vec<PricePoint> {
        let prices = self.prices.read().await;
        let mut points: Vec<PricePoint> = prices.values().cloned().collect();
        points.sort_by(|a, b| a.symbol.cmp(&b.symbol));
        points
    }

    /// Returns the price time series for one symbol.
    #[must_use]
    pub async fn price_history(&self, symbol: &str) -> Vec<PricePoint> {
        self.history
            .read()
            .await
            .get(symbol)
            .cloned()
            .unwrap_or_default()
    }

    /// Returns the price time series for all symbols.
    #[must_use]
    pub async fn all_price_history(&self) -> HashMap<String, Vec<PricePoint>> {
        self.history.read().await.clone()
    }

    /// Returns prediction snapshot history grouped by symbol.
    #[must_use]
    pub async fn predictions(&self) -> HashMap<String, Vec<PredictionSnapshot>> {
        self.predictions.read().await.clone()
    }

    /// Returns the latest likelihood bands grouped by symbol.
    #[must_use]
    pub async fn bands(&self) -> HashMap<String, Vec<LikelihoodBand>> {
        self.bands.read().await.clone()
    }

    /// Returns band history grouped by symbol (chart stripe columns).
    #[must_use]
    pub async fn band_history(&self) -> HashMap<String, Vec<BandHistoryEntry>> {
        self.band_history.read().await.clone()
    }

    /// Returns the latest price-range distributions grouped by symbol (R4).
    #[must_use]
    pub async fn ranges(&self) -> HashMap<String, RangeDistribution> {
        self.ranges.read().await.clone()
    }

    /// Returns the planned orders.
    #[must_use]
    pub async fn orders(&self) -> PlannedOrders {
        self.orders.read().await.clone()
    }

    /// Returns the wallet snapshot, if one was captured (R6).
    #[must_use]
    pub async fn wallet(&self) -> Option<WalletSnapshot> {
        self.wallet.read().await.clone()
    }

    /// Returns the position snapshots (R6).
    #[must_use]
    pub async fn positions(&self) -> Vec<PositionSnapshot> {
        self.positions.read().await.clone()
    }

    /// Returns the placed-order snapshots (R6).
    #[must_use]
    pub async fn trades(&self) -> Vec<OrderSnapshot> {
        self.trades.read().await.clone()
    }

    /// Returns per-feed connectivity and staleness.
    #[must_use]
    pub async fn feed_health(&self) -> HashMap<String, FeedHealth> {
        self.feed_health.read().await.clone()
    }

    /// Returns the number of completed refresh cycles.
    #[must_use]
    pub async fn refresh_count(&self) -> u64 {
        *self.refresh_count.read().await
    }

    /// Returns when the state was last refreshed.
    #[must_use]
    pub async fn updated_at(&self) -> Option<DateTime<Utc>> {
        *self.updated_at.read().await
    }

    /// Records the prediction venues behind the data feeds (REQ-018).
    pub async fn set_venues(&self, venues: Vec<String>) {
        *self.venues.write().await = venues;
    }

    /// Returns the prediction venues behind the data feeds (REQ-018).
    #[must_use]
    pub async fn venues(&self) -> Vec<String> {
        self.venues.read().await.clone()
    }

    /// Records venue-provided time+price history for a symbol (REQ-013).
    ///
    /// Points are deduplicated by `(timestamp, provider)` — the same venue
    /// bucket must not be stored twice when a refresh re-delivers history —
    /// and the series is capped at [`MAX_VENUE_POINTS_PER_SYMBOL`] points,
    /// keeping the most recent.
    pub async fn record_venue_history(&self, symbol: &str, points: Vec<VenuePricePoint>) {
        if points.is_empty() {
            return;
        }
        let mut history = self.venue_history.write().await;
        let series = history.entry(symbol.to_string()).or_default();
        let mut seen: std::collections::HashSet<(i64, String)> = series
            .iter()
            .map(|point| (point.timestamp.timestamp_millis(), point.provider.clone()))
            .collect();
        for point in points {
            let key = (point.timestamp.timestamp_millis(), point.provider.clone());
            if seen.insert(key) {
                series.push(point);
            }
        }
        // Keep the most recent points: sort by time, then trim the front.
        series.sort_by_key(|point| point.timestamp);
        if series.len() > MAX_VENUE_POINTS_PER_SYMBOL {
            let overflow = series.len() - MAX_VENUE_POINTS_PER_SYMBOL;
            series.drain(0..overflow);
        }
    }

    /// Returns venue-provided time+price history grouped by symbol (REQ-013).
    #[must_use]
    pub async fn venue_history(&self) -> HashMap<String, Vec<VenuePricePoint>> {
        self.venue_history.read().await.clone()
    }

    /// Replaces the strategy decision log (REQ-023), capped at
    /// [`MAX_DECISIONS`] entries (the most recent are kept).
    pub async fn set_decisions(&self, mut decisions: Vec<DecisionSnapshot>) {
        if decisions.len() > MAX_DECISIONS {
            let overflow = decisions.len() - MAX_DECISIONS;
            decisions.drain(0..overflow);
        }
        *self.decisions.write().await = decisions;
    }

    /// Returns the strategy decision log (REQ-023).
    #[must_use]
    pub async fn decisions(&self) -> Vec<DecisionSnapshot> {
        self.decisions.read().await.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Timelike;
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
            strike: None,
            oracle_price: None,
            volume: 0.0,
            close_time: None,
            captured_at: Utc::now(),
            provider: "SIMULATED".to_string(),
        }
    }

    #[tokio::test]
    async fn prices_are_stored_and_listed() {
        let state = MonitoringState::new();
        let base = DateTime::from_timestamp(1_700_000_000, 0).unwrap();
        let mut first = price_point("BTC-USD", 50_000);
        first.updated_at = base;
        state.record_price(first).await;
        state.record_price(price_point("AAPL", 150)).await;
        // A later timestamp appends a new point; the latest price updates.
        let mut second = price_point("BTC-USD", 51_000);
        second.updated_at = base + chrono::Duration::seconds(1);
        state.record_price(second).await;

        let prices = state.prices().await;
        assert_eq!(prices.len(), 2);
        assert_eq!(prices[0].symbol, "AAPL");
        assert_eq!(prices[1].last_price.amount(), dec!(51_000));

        let history = state.price_history("BTC-USD").await;
        assert_eq!(history.len(), 2);
        assert!(state.updated_at().await.is_some());
    }

    #[tokio::test]
    async fn duplicate_timestamps_replace_instead_of_appending() {
        // A refresh cycle can record the same symbol twice at the same
        // millisecond (live tickers + exchange market data); the second
        // point must replace the first, not append a duplicate timestamp.
        let state = MonitoringState::new();
        let mut point = price_point("BTC-USD", 50_000);
        state.record_price(point.clone()).await;
        point.last_price = Money::new(rust_decimal::Decimal::from(51_000), "USD");
        state.record_price(point).await;

        let history = state.price_history("BTC-USD").await;
        assert_eq!(history.len(), 1);
        assert_eq!(
            history[0].last_price.amount(),
            rust_decimal::Decimal::from(51_000)
        );
    }

    #[tokio::test]
    async fn timestamps_are_truncated_to_milliseconds() {
        let nanos_time = DateTime::from_timestamp_millis(1_700_000_000_123)
            .unwrap()
            .with_nanosecond(456_789_101)
            .unwrap();
        let state = MonitoringState::new();
        let mut point = price_point("BTC-USD", 50_000);
        point.updated_at = nanos_time;
        state.record_price(point).await;

        let stored = state.price_history("BTC-USD").await;
        // Millisecond precision: sub-millisecond nanoseconds are dropped.
        assert_eq!(stored[0].updated_at.nanosecond() % 1_000_000, 0);
        assert_eq!(
            stored[0].updated_at.timestamp_millis(),
            nanos_time.timestamp_millis()
        );

        let mut snap = snapshot("BTC-USD", 0.5);
        snap.captured_at = nanos_time;
        state.push_prediction(snap).await;
        let predictions = state.predictions().await;
        assert_eq!(
            predictions["BTC-USD"][0].captured_at.nanosecond() % 1_000_000,
            0
        );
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

    #[tokio::test]
    async fn wallet_positions_and_trades_are_served() {
        let state = MonitoringState::new();
        assert!(state.wallet().await.is_none());
        assert_eq!(state.positions().await.len(), 0);
        assert_eq!(state.trades().await.len(), 0);

        let wallet = Wallet::with_cash("USD", Money::new(dec!(100_000), "USD"));
        state
            .set_wallet(WalletSnapshot::from_wallet(&wallet, Utc::now()))
            .await;
        state
            .set_positions(vec![PositionSnapshot {
                symbol: "BTC-USD".to_string(),
                exchange: "SIMULATED".to_string(),
                quantity: 1.0,
                average_cost: Some(49_000.0),
                current_price: 50_000.0,
                market_value: 50_000.0,
                unrealized_pnl: Some(1_000.0),
                updated_at: Utc::now(),
            }])
            .await;

        let wallet = state.wallet().await.unwrap();
        assert_eq!(wallet.cash, 100_000.0);
        assert_eq!(wallet.position_count, 0);
        assert_eq!(state.positions().await.len(), 1);
    }

    #[tokio::test]
    async fn trades_are_capped() {
        let state = MonitoringState::new();
        let order = Order::market("order-1", "BTC-USD", "SIMULATED", OrderDirection::Buy, 1);
        let snapshot = OrderSnapshot::from_order(&order);
        state.set_trades(vec![snapshot; MAX_TRADES + 5]).await;
        assert_eq!(state.trades().await.len(), MAX_TRADES);
    }

    #[tokio::test]
    async fn feed_health_tracks_success_and_failure() {
        let state = MonitoringState::new();
        let now = Utc::now();
        state.record_feed_success("exchange", now).await;
        state.record_feed_failure("predictions", "boom", now).await;

        let health = state.feed_health().await;
        let exchange = &health["exchange"];
        assert!(exchange.up);
        assert_eq!(exchange.updates, 1);
        assert!(exchange.last_success.is_some());
        assert!(exchange.last_error.is_none());

        let predictions = &health["predictions"];
        assert!(!predictions.up);
        assert_eq!(predictions.failures, 1);
        assert_eq!(predictions.last_error.as_deref(), Some("boom"));

        // A later success clears the error.
        state.record_feed_success("predictions", now).await;
        let health = state.feed_health().await;
        assert!(health["predictions"].up);
        assert!(health["predictions"].last_error.is_none());
        assert_eq!(health["predictions"].updates, 1);
    }

    #[tokio::test]
    async fn refresh_count_increases() {
        let state = MonitoringState::new();
        assert_eq!(state.refresh_count().await, 0);
        state.record_refresh().await;
        state.record_refresh().await;
        assert_eq!(state.refresh_count().await, 2);
    }
}
