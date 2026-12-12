//! Monitoring refresh loop.
//!
//! [`MonitoringRunner`] periodically pulls exchange prices and prediction
//! market snapshots into the shared [`MonitoringState`], derives likelihood
//! bands for the chart stripes, and (optionally) records the bot's planned
//! rebalancing orders so the web view can show how the bot trades.

use std::sync::Arc;
use std::time::Duration;

use rust_decimal::prelude::ToPrimitive;
use tracing::{info, warn};

use crate::domain::{DesiredAllocation, PlannedOrder, PlannedOrders};
use crate::exchange::ExchangeProvider;
use crate::prediction::{build_likelihood_bands, PredictionMarketProvider};
use crate::strategy::{BalancerConfig, BalancerEngine, RebalancePlan};

use super::state::{MonitoringState, PricePoint};

/// Default refresh interval for the monitoring loop.
pub const DEFAULT_REFRESH_INTERVAL: Duration = Duration::from_secs(15);

/// Price spread (relative to the current price) covered by the stripes.
pub const BAND_SPREAD: f64 = 0.05;

/// Number of horizontal stripes drawn around the current price.
pub const BAND_COUNT: usize = 12;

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
    plan_account: Option<String>,
    plan_target: Option<DesiredAllocation>,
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
            plan_account: None,
            plan_target: None,
        }
    }

    /// Adds a rebalancing plan to monitor.
    ///
    /// Each refresh recomputes the plan for `account_id` against `target`
    /// and stores it as planned orders in the state.
    #[must_use]
    pub fn with_plan(mut self, account_id: impl Into<String>, target: DesiredAllocation) -> Self {
        let config = BalancerConfig {
            dry_run: true,
            ..BalancerConfig::default()
        };
        self.engine = Some(BalancerEngine::new(Arc::clone(&self.exchange), config));
        self.plan_account = Some(account_id.into());
        self.plan_target = Some(target);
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
        self.refresh_prices().await;
        self.refresh_predictions().await;
        self.refresh_bands().await;
        self.refresh_orders().await;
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

    async fn refresh_prices(&self) {
        for symbol in &self.symbols {
            match self.exchange.get_market_data(symbol).await {
                Ok(data) => {
                    self.state
                        .record_price(PricePoint::from_market_data(&data))
                        .await;
                }
                Err(e) => {
                    warn!("failed to fetch price for {symbol}: {e}");
                }
            }
        }
    }

    async fn refresh_predictions(&self) {
        for (slug, symbol) in &self.markets {
            match self.provider.snapshot(slug, symbol).await {
                Ok(snapshot) => {
                    self.state.push_prediction(snapshot).await;
                }
                Err(e) => {
                    warn!("failed to fetch prediction market {slug}: {e}");
                }
            }
        }
    }

    async fn refresh_bands(&self) {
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
    }

    async fn refresh_orders(&mut self) {
        let (Some(engine), Some(account_id), Some(target)) = (
            self.engine.as_mut(),
            self.plan_account.as_deref(),
            self.plan_target.as_ref(),
        ) else {
            return;
        };

        match engine.create_plan(account_id, target).await {
            Ok(plan) => {
                let orders = plan_to_orders(&plan, account_id);
                self.state.set_orders(orders).await;
            }
            Err(e) => {
                warn!("failed to create monitoring plan: {e}");
            }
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
            .add_market(
                "btc-50k",
                "Will BTC stay above 50k?",
                0.6,
                Some(dec!(50_000)),
                500.0,
            )
            .await;
        provider
            .add_market(
                "eth-3k",
                "Will ETH stay above 3k?",
                0.4,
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
    }

    #[tokio::test]
    async fn refresh_once_derives_bands() {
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
            assert!(band.probability >= 0.0 && band.probability <= 1.0);
        }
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
    }
}
