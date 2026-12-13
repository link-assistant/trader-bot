//! Monitoring refresh loop.
//!
//! [`MonitoringRunner`] periodically advances the exchange simulation, pulls
//! exchange prices (optionally overridden by a live Binance feed), fetches
//! prediction-market snapshots in batches, derives likelihood bands and
//! price-range distributions, and records how the bot trades (wallet,
//! positions, placed orders). Per-feed connectivity and staleness are
//! recorded for the health and metrics endpoints.

use std::sync::Arc;
use std::time::Duration;

use chrono::{DateTime, Utc};
use rust_decimal::prelude::ToPrimitive;
use rust_decimal::Decimal;
use tracing::{debug, info, warn};

use crate::domain::{DesiredAllocation, Money, PlannedOrder, PlannedOrders};
use crate::exchange::ExchangeProvider;
use crate::prediction::{
    build_likelihood_bands, build_range_distributions, BinancePriceProvider, LiveTicker,
    PredictionMarket, PredictionMarketProvider, PredictionSnapshot,
};
use crate::strategy::{BalancerConfig, BalancerEngine, RebalancePlan};

use super::cache::TtlCache;
use super::state::{
    DecisionSnapshot, MonitoringState, OrderSnapshot, PositionSnapshot, PricePoint, WalletSnapshot,
};

/// Default refresh interval for the monitoring loop.
pub const DEFAULT_REFRESH_INTERVAL: Duration = Duration::from_secs(15);

/// Price spread (relative to the current price) covered by the stripes.
///
/// Wide enough to span ~2.4σ of a typical weekly prediction distribution so
/// the stripes show a visible peak-to-tail gradient instead of a flat top.
pub const BAND_SPREAD: f64 = 0.12;

/// Number of horizontal stripes drawn around the current price.
pub const BAND_COUNT: usize = 12;

/// Number of equal-width buckets in the R4 price-range distribution.
pub const RANGE_BUCKETS: usize = 24;

/// Feed identifier for exchange market data.
pub const FEED_EXCHANGE: &str = "exchange";

/// Feed identifier for prediction-market data.
pub const FEED_PREDICTIONS: &str = "predictions";

/// Feed identifier for the live (Binance) price feed.
pub const FEED_LIVE_PRICES: &str = "live_prices";

/// Feed identifier for the trading loop.
pub const FEED_TRADING: &str = "trading";

/// A prediction market whose metadata was cached at startup.
///
/// Metadata (id, strike, close time, ...) is fetched once per slug; each
/// refresh only refetches the cheap batched probabilities.
#[derive(Debug, Clone)]
struct CachedMarket {
    market_id: String,
    slug: String,
    symbol: String,
    strike: Option<Decimal>,
    oracle_price: Option<Decimal>,
    oracle_currency: Option<String>,
    volume: f64,
    close_time: Option<DateTime<Utc>>,
    /// Venue that lists this market (snapshot provenance, REQ-005).
    provider: String,
}

impl CachedMarket {
    fn from_market(market: &PredictionMarket, symbol: &str) -> Self {
        Self {
            market_id: market.id.clone(),
            slug: market.slug.clone(),
            symbol: symbol.to_string(),
            strike: market.strike,
            oracle_price: market.oracle_price,
            oracle_currency: market.oracle_currency.clone(),
            volume: market.volume,
            close_time: market.close_time,
            provider: market.provider.clone(),
        }
    }

    fn snapshot(&self, probability: f64, captured_at: DateTime<Utc>) -> PredictionSnapshot {
        let oracle_price = self
            .oracle_price
            .map(|price| Money::new(price, self.oracle_currency.as_deref().unwrap_or("USD")));
        PredictionSnapshot {
            market_id: self.market_id.clone(),
            slug: self.slug.clone(),
            symbol: self.symbol.clone(),
            probability,
            strike: self.strike,
            oracle_price,
            volume: self.volume,
            close_time: self.close_time,
            captured_at,
            provider: self.provider.clone(),
        }
    }
}

/// What the bot should do on each refresh.
#[derive(Debug, Clone)]
struct PlanConfig {
    account_id: String,
    target: DesiredAllocation,
    dry_run: bool,
}

/// Pulls market data into [`MonitoringState`] on a fixed interval.
pub struct MonitoringRunner<E, P>
where
    E: ExchangeProvider,
{
    exchange: Arc<E>,
    provider: Arc<P>,
    state: Arc<MonitoringState>,
    symbols: Vec<String>,
    markets: Vec<(String, String)>,
    interval: Duration,
    engine: Option<BalancerEngine<E>>,
    plan: Option<PlanConfig>,
    live_prices: Option<Arc<BinancePriceProvider>>,
    market_cache: Vec<CachedMarket>,
    price_cache: Option<Arc<TtlCache<Vec<LiveTicker>>>>,
}

impl<E, P> MonitoringRunner<E, P>
where
    E: ExchangeProvider,
    P: PredictionMarketProvider,
{
    /// Creates a runner for the given symbols and prediction markets.
    ///
    /// `markets` maps prediction market slugs to the exchange symbol they
    /// track (e.g., `"bitcoin-price-usd"` -> `"BTC-USD"`).
    #[must_use]
    pub fn new(
        exchange: Arc<E>,
        provider: Arc<P>,
        state: Arc<MonitoringState>,
        symbols: Vec<String>,
        markets: Vec<(String, String)>,
        interval: Duration,
    ) -> Self {
        Self {
            exchange,
            provider,
            state,
            symbols,
            markets,
            interval,
            engine: None,
            plan: None,
            live_prices: None,
            market_cache: Vec::new(),
            price_cache: None,
        }
    }

    /// Enables the live-price TTL cache (data collection with caching).
    ///
    /// A refresh inside the TTL window reuses the fresh cached batch instead
    /// of re-hitting the venue; when the venue is unreachable the last good
    /// batch is served as a stale fallback so the view keeps real data.
    #[must_use]
    pub fn with_price_cache(mut self, ttl: Duration) -> Self {
        self.price_cache = Some(Arc::new(TtlCache::new(ttl)));
        self
    }

    /// Adds a dry-run rebalancing plan to monitor.
    ///
    /// Each refresh recomputes the plan for `account_id` against `target`
    /// and stores it as planned orders in the state (no orders are placed).
    #[must_use]
    pub fn with_plan(mut self, account_id: impl Into<String>, target: DesiredAllocation) -> Self {
        let config = BalancerConfig {
            dry_run: true,
            order_delay_ms: 0,
            ..BalancerConfig::default()
        };
        self.engine = Some(BalancerEngine::new(Arc::clone(&self.exchange), config));
        self.plan = Some(PlanConfig {
            account_id: account_id.into(),
            target,
            dry_run: true,
        });
        self
    }

    /// Adds live trading to monitor (R6).
    ///
    /// Each refresh runs a real rebalancing cycle for `account_id` against
    /// `target` on the exchange, then records the wallet, positions, and the
    /// orders the bot placed (status and fills).
    #[must_use]
    pub fn with_trading(
        mut self,
        account_id: impl Into<String>,
        target: DesiredAllocation,
    ) -> Self {
        let config = BalancerConfig {
            dry_run: false,
            order_delay_ms: 0,
            ..BalancerConfig::default()
        };
        self.engine = Some(BalancerEngine::new(Arc::clone(&self.exchange), config));
        self.plan = Some(PlanConfig {
            account_id: account_id.into(),
            target,
            dry_run: false,
        });
        self
    }

    /// Enables live exchange prices (R5) from the Binance public feed.
    ///
    /// Each refresh fetches batched 24h tickers and overrides the exchange
    /// prices so the chart and the bot both trade on live data.
    #[must_use]
    pub fn with_live_prices(mut self, provider: Arc<BinancePriceProvider>) -> Self {
        self.live_prices = Some(provider);
        self
    }

    /// Returns the refresh interval.
    #[must_use]
    pub const fn interval(&self) -> Duration {
        self.interval
    }

    /// Performs a single refresh of prices, predictions, bands and orders.
    ///
    /// Individual failures are logged and skipped so one bad symbol does not
    /// abort the whole refresh.
    pub async fn refresh_once(&mut self) {
        let now = Utc::now();
        self.advance().await;
        self.refresh_live_prices(now).await;
        self.refresh_prices(now).await;
        self.refresh_predictions(now).await;
        self.refresh_bands_and_ranges(now).await;
        self.refresh_trading(now).await;
        self.state.record_refresh().await;
    }

    /// Runs the refresh loop until interrupted (Ctrl-C).
    pub async fn run(&mut self) {
        info!(
            "Monitoring loop started (interval: {}s)",
            self.interval.as_secs()
        );
        loop {
            self.refresh_once().await;
            tokio::select! {
                _ = tokio::time::sleep(self.interval) => {}
                _ = tokio::signal::ctrl_c() => {
                    info!("Monitoring loop stopped");
                    break;
                }
            }
        }
    }

    /// Advances the exchange simulation and the prediction providers so the
    /// view shows moving data between refreshes (review item 4).
    async fn advance(&self) {
        if let Err(e) = self.exchange.advance().await {
            warn!("failed to advance exchange simulation: {e}");
        }
        if let Err(e) = self.provider.advance().await {
            warn!("failed to advance prediction markets: {e}");
        }
    }

    /// Fetches live tickers and overrides the exchange prices (R5).
    ///
    /// With a price cache enabled, a refresh inside the TTL window reuses the
    /// fresh cached batch (no HTTP), and a venue failure falls back to the
    /// last good batch so the chart keeps real collected data.
    async fn refresh_live_prices(&self, now: DateTime<Utc>) {
        let Some(provider) = &self.live_prices else {
            return;
        };
        let cache_key = self.symbols.join(",");

        // Fresh cached batch: skip the venue entirely (no health record —
        // nothing was fetched this cycle).
        if let Some(cache) = &self.price_cache {
            if let Some(tickers) = cache.fresh(&cache_key, now) {
                debug!("serving {} cached live tickers", tickers.len());
                self.apply_live_tickers(&tickers, now).await;
                return;
            }
        }

        match provider.tickers(&self.symbols).await {
            Ok(tickers) => {
                if let Some(cache) = &self.price_cache {
                    cache.insert(&cache_key, tickers.clone(), now);
                }
                let recorded = self.apply_live_tickers(&tickers, now).await;
                if recorded > 0 {
                    self.state.record_feed_success(FEED_LIVE_PRICES, now).await;
                } else {
                    self.state
                        .record_feed_failure(FEED_LIVE_PRICES, "no tickers returned", now)
                        .await;
                }
            }
            Err(e) => {
                // Stale fallback: keep showing the last collected tickers
                // while the feed health honestly records the failure.
                if let Some(cache) = &self.price_cache {
                    if let Some(entry) = cache.stale(&cache_key) {
                        warn!(
                            "live price feed failed: {e}; serving {} cached tickers from {}",
                            entry.value.len(),
                            entry.stored_at
                        );
                        self.apply_live_tickers(&entry.value, now).await;
                        self.state
                            .record_feed_failure(
                                FEED_LIVE_PRICES,
                                &format!("{e}; served {} stale cached tickers", entry.value.len()),
                                now,
                            )
                            .await;
                        return;
                    }
                }
                warn!("live price feed failed: {e}");
                self.state
                    .record_feed_failure(FEED_LIVE_PRICES, &e.to_string(), now)
                    .await;
            }
        }
    }

    /// Applies live tickers to the exchange and the recorded state.
    ///
    /// Returns how many prices were recorded.
    async fn apply_live_tickers(&self, tickers: &[LiveTicker], now: DateTime<Utc>) -> usize {
        let mut recorded = 0;
        for ticker in tickers {
            let last = Decimal::from_f64_retain(ticker.last_price).unwrap_or_default();
            let price = Money::new(last, "USD");
            if let Err(e) = self
                .exchange
                .override_price(&ticker.symbol, price.clone())
                .await
            {
                warn!("failed to override price for {}: {e}", ticker.symbol);
                continue;
            }
            let high = Decimal::from_f64_retain(ticker.high_24h);
            let low = Decimal::from_f64_retain(ticker.low_24h);
            self.state
                .record_price(PricePoint {
                    symbol: ticker.symbol.clone(),
                    last_price: price,
                    bid: None,
                    ask: None,
                    high_24h: high.map(|value| Money::new(value, "USD")),
                    low_24h: low.map(|value| Money::new(value, "USD")),
                    updated_at: now,
                })
                .await;
            recorded += 1;
        }
        recorded
    }

    /// Pulls the latest market data for every tracked symbol.
    async fn refresh_prices(&self, now: DateTime<Utc>) {
        let mut recorded = 0;
        let mut last_error: Option<String> = None;
        for symbol in &self.symbols {
            match self.exchange.get_market_data(symbol).await {
                Ok(data) => {
                    self.state
                        .record_price(PricePoint::from_market_data(&data))
                        .await;
                    recorded += 1;
                }
                Err(e) => {
                    warn!("failed to fetch price for {symbol}: {e}");
                    last_error = Some(e.to_string());
                }
            }
        }
        if recorded > 0 {
            self.state.record_feed_success(FEED_EXCHANGE, now).await;
        } else if let Some(error) = last_error {
            self.state
                .record_feed_failure(FEED_EXCHANGE, &error, now)
                .await;
        }
    }

    /// Fetches prediction snapshots: metadata once per slug, then batched
    /// probabilities on every refresh (review item 6).
    async fn refresh_predictions(&mut self, now: DateTime<Utc>) {
        self.load_market_metadata().await;
        if self.market_cache.is_empty() {
            self.state
                .record_feed_failure(FEED_PREDICTIONS, "no prediction markets available", now)
                .await;
            return;
        }

        let ids: Vec<String> = self
            .market_cache
            .iter()
            .map(|cached| cached.market_id.clone())
            .collect();
        match self.provider.get_probabilities(&ids).await {
            Ok(probabilities) => {
                let mut recorded = 0;
                for cached in &self.market_cache {
                    let Some(probability) = probabilities.get(&cached.market_id) else {
                        continue;
                    };
                    self.state
                        .push_prediction(cached.snapshot(*probability, now))
                        .await;
                    recorded += 1;
                }
                if recorded > 0 {
                    self.state.record_feed_success(FEED_PREDICTIONS, now).await;
                } else {
                    self.state
                        .record_feed_failure(
                            FEED_PREDICTIONS,
                            "provider returned no probabilities",
                            now,
                        )
                        .await;
                }
            }
            Err(e) => {
                warn!("failed to fetch prediction probabilities: {e}");
                self.state
                    .record_feed_failure(FEED_PREDICTIONS, &e.to_string(), now)
                    .await;
            }
        }
    }

    /// Loads metadata for slugs not yet cached (retries until at least one
    /// market is available, then stops retrying to avoid hammering a dead
    /// venue).
    ///
    /// Uses [`PredictionMarketProvider::discover_markets`] so one slug can
    /// collect markets from every venue the provider aggregates (REQ-005),
    /// records the venue list for the web view (REQ-018), and pulls each
    /// venue's own time+price history once (REQ-013).
    async fn load_market_metadata(&mut self) {
        if !self.market_cache.is_empty() {
            return;
        }
        for (slug, symbol) in &self.markets {
            match self.provider.discover_markets(slug).await {
                Ok(markets) => {
                    for market in markets {
                        self.market_cache
                            .push(CachedMarket::from_market(&market, symbol));
                    }
                }
                Err(e) => warn!("failed to load prediction markets for {slug}: {e}"),
            }
        }

        // Venues behind this provider (REQ-018): the aggregated provider
        // lists every venue it fans out to.
        self.state.set_venues(self.provider.venue_ids()).await;

        // Venue-provided time+price history (REQ-013): fetched once per
        // slug; venues without a history endpoint return empty and are
        // simply skipped.
        for (slug, symbol) in &self.markets {
            match self.provider.market_history(slug).await {
                Ok(points) if !points.is_empty() => {
                    self.state.record_venue_history(symbol, points).await;
                }
                Ok(_) => {}
                Err(e) => warn!("failed to load venue history for {slug}: {e}"),
            }
        }
    }

    /// Derives likelihood bands (chart stripes) and price-range
    /// distributions (R4 overlays) from the stored snapshots.
    async fn refresh_bands_and_ranges(&self, _now: DateTime<Utc>) {
        let predictions = self.state.predictions().await;
        let prices = self.state.prices().await;
        for price in &prices {
            let history = match predictions.get(&price.symbol) {
                Some(history) if !history.is_empty() => history,
                _ => continue,
            };
            let center = price.last_price.amount().to_f64().unwrap_or(0.0);
            let bands = build_likelihood_bands(history, center, BAND_SPREAD, BAND_COUNT);
            self.state.record_bands(&price.symbol, bands).await;
        }

        let all: Vec<PredictionSnapshot> = predictions.values().flatten().cloned().collect();
        for distribution in build_range_distributions(&all, RANGE_BUCKETS) {
            self.state.record_range(distribution).await;
        }
    }

    /// Runs the configured plan (dry-run or live trading) and records the
    /// bot-monitoring view (R6): wallet, positions, placed orders.
    async fn refresh_trading(&mut self, now: DateTime<Utc>) {
        let (Some(config), Some(engine)) = (self.plan.as_ref(), self.engine.as_mut()) else {
            return;
        };

        if config.dry_run {
            match engine.create_plan(&config.account_id, &config.target).await {
                Ok(plan) => {
                    let orders = plan_to_orders(&plan, &config.account_id);
                    self.state.set_orders(orders).await;
                    self.state
                        .set_decisions(plan_to_decisions(&plan, now))
                        .await;
                    self.state.record_feed_success(FEED_TRADING, now).await;
                }
                Err(e) => {
                    warn!("failed to create monitoring plan: {e}");
                    self.state
                        .record_feed_failure(FEED_TRADING, &e.to_string(), now)
                        .await;
                }
            }
            return;
        }

        match engine.rebalance(&config.account_id, &config.target).await {
            Ok(result) => {
                if let Some(error) = &result.error {
                    warn!("rebalance cycle incomplete: {error}");
                }
                self.state
                    .set_decisions(plan_to_decisions(&result.plan, now))
                    .await;
                self.record_exchange_activity(&config.account_id, now).await;
                if result.success {
                    self.state.record_feed_success(FEED_TRADING, now).await;
                } else {
                    let error = result
                        .error
                        .clone()
                        .unwrap_or_else(|| "rebalance failed".to_string());
                    self.state
                        .record_feed_failure(FEED_TRADING, &error, now)
                        .await;
                }
            }
            Err(e) => {
                warn!("failed to rebalance: {e}");
                self.state
                    .record_feed_failure(FEED_TRADING, &e.to_string(), now)
                    .await;
            }
        }
    }

    /// Records wallet, positions, and placed orders from the exchange (R6).
    async fn record_exchange_activity(&self, account_id: &str, now: DateTime<Utc>) {
        match self.exchange.get_wallet(account_id).await {
            Ok(wallet) => {
                let positions: Vec<PositionSnapshot> = wallet
                    .positions()
                    .iter()
                    .map(|position| PositionSnapshot::from_position(position, now))
                    .collect();
                self.state.set_positions(positions).await;
                self.state
                    .set_wallet(WalletSnapshot::from_wallet(&wallet, now))
                    .await;
            }
            Err(e) => warn!("failed to record wallet: {e}"),
        }

        match self.exchange.get_orders(account_id).await {
            Ok(orders) => {
                let trades: Vec<OrderSnapshot> =
                    orders.iter().map(OrderSnapshot::from_order).collect();
                self.state.set_trades(trades).await;
            }
            Err(e) => warn!("failed to record orders: {e}"),
        }
    }
}

/// Converts a rebalance plan into displayable planned orders.
fn plan_to_orders(plan: &RebalancePlan, account_id: &str) -> PlannedOrders {
    let mut orders = PlannedOrders::new();
    for action in &plan.actions {
        orders.add_order(PlannedOrder::from_rebalance_action(action, account_id));
    }
    orders.set_total_buy_value(plan.total_buy_value.clone());
    orders.set_total_sell_value(plan.total_sell_value.clone());
    orders
}

/// Converts a rebalance plan into the strategy decision log (REQ-023).
///
/// The reason is built from the action data: allocation drift between the
/// current and target percentage, the trade direction, and the plan's
/// priority ranking.
fn plan_to_decisions(plan: &RebalancePlan, now: DateTime<Utc>) -> Vec<DecisionSnapshot> {
    plan.actions
        .iter()
        .map(|action| {
            let drift = (action.target_percent - action.current_percent)
                .to_f64()
                .unwrap_or(0.0);
            let direction = if action.is_buy() { "buy" } else { "sell" };
            DecisionSnapshot {
                symbol: action.symbol.clone(),
                exchange: action.exchange.clone(),
                direction: action.direction,
                lots: action.lots,
                reason: format!(
                    "{direction} {lots} lot(s) of {symbol} on {exchange}: allocation drifts from {current}% to {target}% ({drift:+.2} pp, priority #{priority})",
                    lots = action.lots,
                    symbol = action.symbol,
                    exchange = action.exchange,
                    current = action.current_percent,
                    target = action.target_percent,
                    priority = action.priority + 1,
                ),
                decided_at: now,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::prediction::{BinancePriceProvider, SimulatedPredictionProvider};
    use crate::simulator::SimulatedExchange;
    use axum::response::IntoResponse;
    use rust_decimal_macros::dec;
    use std::sync::atomic::{AtomicUsize, Ordering};

    /// Spawns a ticker fixture that counts requests and starts returning
    /// HTTP 500 once `fail_after` requests have been served.
    async fn spawn_counting_ticker_fixture(fail_after: usize) -> (String, Arc<AtomicUsize>) {
        let hits = Arc::new(AtomicUsize::new(0));
        let counter = Arc::clone(&hits);
        let app = axum::Router::new().route(
            "/api/v3/ticker/24hr",
            axum::routing::get(move || {
                let counter = Arc::clone(&counter);
                async move {
                    let hit = counter.fetch_add(1, Ordering::SeqCst);
                    if hit >= fail_after {
                        axum::http::StatusCode::INTERNAL_SERVER_ERROR.into_response()
                    } else {
                        axum::Json(serde_json::json!([{
                            "symbol": "BTCUSDT",
                            "priceChange": "123.45",
                            "lastPrice": "99338.02",
                            "highPrice": "100500.00",
                            "lowPrice": "98000.10",
                            "volume": "1234.567",
                        }]))
                        .into_response()
                    }
                }
            }),
        );
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("bind fixture server");
        let addr = listener.local_addr().expect("local addr");
        tokio::spawn(async move {
            axum::serve(listener, app).await.expect("serve fixture");
        });
        (format!("http://{addr}"), hits)
    }

    async fn setup() -> (Arc<SimulatedExchange>, Arc<SimulatedPredictionProvider>) {
        let exchange = SimulatedExchange::new("USD");
        exchange.add_instrument("BTC-USD", "Bitcoin", dec!(50_000), 1);
        exchange.add_instrument("ETH-USD", "Ethereum", dec!(3_000), 1);
        exchange.create_account("monitor_account", dec!(100_000));

        let provider = SimulatedPredictionProvider::new();
        provider
            .add_range_market(
                "btc-50k",
                "Will BTC stay above $50,000?",
                0.6,
                Some(dec!(50_000)),
                Some(Utc::now() + chrono::Duration::days(7)),
                Some(dec!(50_000)),
                500.0,
            )
            .await;
        provider
            .add_range_market(
                "eth-3k",
                "Will ETH stay above $3,000?",
                0.4,
                Some(dec!(3_000)),
                Some(Utc::now() + chrono::Duration::days(7)),
                Some(dec!(3_000)),
                300.0,
            )
            .await;
        (Arc::new(exchange), Arc::new(provider))
    }

    #[tokio::test]
    async fn refresh_once_populates_prices_and_predictions() {
        let (exchange, provider) = setup().await;
        let state = Arc::new(MonitoringState::new());
        let mut runner = MonitoringRunner::new(
            Arc::clone(&exchange),
            Arc::clone(&provider),
            Arc::clone(&state),
            vec!["BTC-USD".to_string(), "ETH-USD".to_string()],
            vec![
                ("btc-50k".to_string(), "BTC-USD".to_string()),
                ("eth-3k".to_string(), "ETH-USD".to_string()),
            ],
            Duration::from_secs(1),
        );

        runner.refresh_once().await;

        let prices = state.prices().await;
        assert_eq!(prices.len(), 2);
        assert_eq!(prices[0].symbol, "BTC-USD");

        let predictions = state.predictions().await;
        assert_eq!(predictions["BTC-USD"].len(), 1);
        assert_eq!(predictions["ETH-USD"].len(), 1);
        assert!(state.updated_at().await.is_some());
        assert_eq!(state.refresh_count().await, 1);
    }

    #[tokio::test]
    async fn refresh_once_derives_bands_and_ranges() {
        let (exchange, provider) = setup().await;
        let state = Arc::new(MonitoringState::new());
        let mut runner = MonitoringRunner::new(
            Arc::clone(&exchange),
            Arc::clone(&provider),
            Arc::clone(&state),
            vec!["BTC-USD".to_string()],
            vec![("btc-50k".to_string(), "BTC-USD".to_string())],
            Duration::from_secs(1),
        );

        runner.refresh_once().await;

        let bands = state.bands().await;
        let btc_bands = &bands["BTC-USD"];
        assert_ne!(btc_bands.len(), 0);
        for band in btc_bands {
            assert!((0.0..=1.0).contains(&band.probability));
        }

        let ranges = state.ranges().await;
        let distribution = &ranges["BTC-USD"];
        assert_ne!(distribution.buckets.len(), 0);
        assert!(distribution.percentiles.p10 <= distribution.percentiles.q1);
        assert!(distribution.percentiles.q3 <= distribution.percentiles.p90);
    }

    #[tokio::test]
    async fn refresh_once_records_planned_orders() {
        let (exchange, provider) = setup().await;
        let state = Arc::new(MonitoringState::new());

        let mut target = DesiredAllocation::new();
        target.set("BTC-USD", dec!(100));

        let mut runner = MonitoringRunner::new(
            Arc::clone(&exchange),
            Arc::clone(&provider),
            Arc::clone(&state),
            vec!["BTC-USD".to_string()],
            vec![("btc-50k".to_string(), "BTC-USD".to_string())],
            Duration::from_secs(1),
        )
        .with_plan("monitor_account", target);

        runner.refresh_once().await;

        let orders = state.orders().await;
        assert!(
            !orders.is_empty(),
            "expected buy orders for an unbalanced portfolio"
        );
    }

    #[tokio::test]
    async fn trading_mode_records_wallet_positions_and_orders() {
        let (exchange, provider) = setup().await;
        let state = Arc::new(MonitoringState::new());

        let mut target = DesiredAllocation::new();
        target.set("BTC-USD", dec!(100));

        let mut runner = MonitoringRunner::new(
            Arc::clone(&exchange),
            Arc::clone(&provider),
            Arc::clone(&state),
            vec!["BTC-USD".to_string()],
            vec![("btc-50k".to_string(), "BTC-USD".to_string())],
            Duration::from_secs(1),
        )
        .with_trading("monitor_account", target);

        runner.refresh_once().await;

        let wallet = state.wallet().await;
        assert!(wallet.is_some(), "expected a wallet snapshot");
        let wallet = wallet.unwrap();
        assert_eq!(wallet.base_currency, "USD");
        assert!(wallet.total_value > 0.0);

        let positions = state.positions().await;
        assert!(
            !positions.is_empty(),
            "expected a position after buying toward the target"
        );

        let trades = state.trades().await;
        assert!(
            !trades.is_empty(),
            "expected placed orders after a rebalance cycle"
        );
        assert!(trades.iter().all(|trade| trade.filled_lots > 0));
    }

    #[tokio::test]
    async fn feed_health_is_recorded() {
        let (exchange, provider) = setup().await;
        let state = Arc::new(MonitoringState::new());
        let mut runner = MonitoringRunner::new(
            Arc::clone(&exchange),
            Arc::clone(&provider),
            Arc::clone(&state),
            vec!["BTC-USD".to_string()],
            vec![("btc-50k".to_string(), "BTC-USD".to_string())],
            Duration::from_secs(1),
        );

        runner.refresh_once().await;

        let health = state.feed_health().await;
        assert!(health[FEED_EXCHANGE].up);
        assert!(health[FEED_PREDICTIONS].up);
    }

    #[tokio::test]
    async fn unknown_symbols_are_skipped() {
        let (exchange, provider) = setup().await;
        let state = Arc::new(MonitoringState::new());
        let mut runner = MonitoringRunner::new(
            Arc::clone(&exchange),
            Arc::clone(&provider),
            Arc::clone(&state),
            vec!["NOPE-USD".to_string()],
            vec![("missing-market".to_string(), "NOPE-USD".to_string())],
            Duration::from_secs(1),
        );

        runner.refresh_once().await;

        assert_eq!(state.prices().await.len(), 0);
        assert_eq!(state.predictions().await.len(), 0);
        let health = state.feed_health().await;
        assert!(!health[FEED_EXCHANGE].up);
        assert!(!health[FEED_PREDICTIONS].up);
    }

    #[tokio::test]
    async fn price_cache_serves_fresh_batch_without_refetching() {
        let (exchange, provider) = setup().await;
        let state = Arc::new(MonitoringState::new());
        let (base_url, hits) = spawn_counting_ticker_fixture(usize::MAX).await;
        let mut runner = MonitoringRunner::new(
            Arc::clone(&exchange),
            Arc::clone(&provider),
            Arc::clone(&state),
            vec!["BTC-USD".to_string()],
            vec![("btc-50k".to_string(), "BTC-USD".to_string())],
            Duration::from_secs(1),
        )
        .with_live_prices(Arc::new(BinancePriceProvider::with_base_url(base_url)))
        .with_price_cache(Duration::from_secs(60));

        runner.refresh_once().await;
        runner.refresh_once().await;

        assert_eq!(
            hits.load(Ordering::SeqCst),
            1,
            "the second refresh must reuse the fresh cached batch"
        );
        let health = state.feed_health().await;
        assert!(health[FEED_LIVE_PRICES].up);
    }

    #[tokio::test]
    async fn live_price_history_timestamps_stay_unique() {
        let (exchange, provider) = setup().await;
        let state = Arc::new(MonitoringState::new());
        let (base_url, _hits) = spawn_counting_ticker_fixture(usize::MAX).await;
        let mut runner = MonitoringRunner::new(
            Arc::clone(&exchange),
            Arc::clone(&provider),
            Arc::clone(&state),
            vec!["BTC-USD".to_string()],
            vec![("btc-50k".to_string(), "BTC-USD".to_string())],
            Duration::from_secs(1),
        )
        .with_live_prices(Arc::new(BinancePriceProvider::with_base_url(base_url)))
        .with_price_cache(Duration::from_secs(60));

        // The second refresh serves the cached batch, so the live ticker and
        // the exchange market data are recorded in the same refresh cycle —
        // the exact path that produced duplicate timestamps on the live
        // server (LWC "Value is null").
        runner.refresh_once().await;
        runner.refresh_once().await;

        let history = state.price_history("BTC-USD").await;
        assert!(!history.is_empty(), "live-prices mode must record history");
        let mut seen = std::collections::HashSet::new();
        for point in &history {
            assert!(
                seen.insert(point.updated_at),
                "duplicate timestamp {} in live-prices history",
                point.updated_at
            );
        }
    }

    #[tokio::test]
    async fn price_cache_serves_stale_batch_when_feed_fails() {
        let (exchange, provider) = setup().await;
        let state = Arc::new(MonitoringState::new());
        // The fixture fails from the second request onward.
        let (base_url, _hits) = spawn_counting_ticker_fixture(1).await;
        let mut runner = MonitoringRunner::new(
            Arc::clone(&exchange),
            Arc::clone(&provider),
            Arc::clone(&state),
            vec!["BTC-USD".to_string()],
            vec![("btc-50k".to_string(), "BTC-USD".to_string())],
            Duration::from_secs(1),
        )
        .with_live_prices(Arc::new(BinancePriceProvider::with_base_url(base_url)))
        .with_price_cache(Duration::from_millis(1));

        // First refresh succeeds and primes the cache.
        runner.refresh_once().await;
        // Let the TTL expire so the next refresh must hit the venue.
        tokio::time::sleep(Duration::from_millis(5)).await;
        // Second refresh: the venue fails, the stale cached batch is served.
        runner.refresh_once().await;

        let health = state.feed_health().await;
        assert!(!health[FEED_LIVE_PRICES].up);
        let last_error = health[FEED_LIVE_PRICES]
            .last_error
            .clone()
            .unwrap_or_default();
        assert!(
            last_error.contains("stale"),
            "expected the stale-cache note in the feed error, got: {last_error}"
        );
        // The stale prices still reach the recorded state.
        assert_eq!(state.prices().await.len(), 1);
    }
}
