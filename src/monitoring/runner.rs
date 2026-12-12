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
use tracing::{info, warn};

use crate::domain::{DesiredAllocation, Money, PlannedOrder, PlannedOrders};
use crate::exchange::ExchangeProvider;
use crate::prediction::{
    build_likelihood_bands, build_range_distributions, BinancePriceProvider, PredictionMarket,
    PredictionMarketProvider, PredictionSnapshot,
};
use crate::strategy::{BalancerConfig, BalancerEngine, RebalancePlan};

use super::state::{MonitoringState, OrderSnapshot, PositionSnapshot, PricePoint, WalletSnapshot};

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
        }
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
    async fn refresh_live_prices(&self, now: DateTime<Utc>) {
        let Some(provider) = &self.live_prices else {
            return;
        };
        match provider.tickers(&self.symbols).await {
            Ok(tickers) => {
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
                if recorded > 0 {
                    self.state.record_feed_success(FEED_LIVE_PRICES, now).await;
                } else {
                    self.state
                        .record_feed_failure(FEED_LIVE_PRICES, "no tickers returned", now)
                        .await;
                }
            }
            Err(e) => {
                warn!("live price feed failed: {e}");
                self.state
                    .record_feed_failure(FEED_LIVE_PRICES, &e.to_string(), now)
                    .await;
            }
        }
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
    async fn load_market_metadata(&mut self) {
        if !self.market_cache.is_empty() {
            return;
        }
        for (slug, symbol) in &self.markets {
            match self.provider.get_market(slug).await {
                Ok(market) => self
                    .market_cache
                    .push(CachedMarket::from_market(&market, symbol)),
                Err(e) => warn!("failed to load prediction market {slug}: {e}"),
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::prediction::SimulatedPredictionProvider;
    use crate::simulator::SimulatedExchange;
    use rust_decimal_macros::dec;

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
}
