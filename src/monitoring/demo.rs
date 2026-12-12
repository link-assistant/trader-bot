//! Deterministic demo data for the monitoring web view.
//!
//! Generates a full 24-hour overview (exchange prices, prediction-market
//! history, likelihood bands, and planned orders) from a seeded PRNG so the
//! GitHub Pages demo can ship a static `web/data/overview.json` that exercises
//! the exact same rendering path as the live API. The payload is built through
//! [`MonitoringState`] and [`OverviewResponse::from_state`], guaranteeing the
//! demo JSON always matches the live `/api/v1/overview` shape.

use std::path::Path;

use chrono::{DateTime, Duration, Utc};
use rust_decimal::prelude::ToPrimitive;
use rust_decimal::Decimal;
use rust_decimal_macros::dec;

use crate::domain::{Money, PlannedOrder, PlannedOrders};
use crate::prediction::{build_likelihood_bands, PredictionSnapshot};

use super::runner::{BAND_COUNT, BAND_SPREAD};
use super::server::OverviewResponse;
use super::state::{MonitoringState, PricePoint};

/// Seed for the demo PRNG (fixed so generated data is reproducible).
const DEMO_SEED: u32 = 0x7c3e_9a11;

/// Number of price points per symbol covering the demo window.
const DEMO_POINTS: usize = 288;

/// Minutes between demo price points (24h / 288 = 5 minutes).
const DEMO_STEP_MINUTES: i64 = 5;

/// Number of prediction snapshots per symbol (every 2 hours).
const DEMO_SNAPSHOTS: usize = 13;

/// Hours between prediction snapshots.
const DEMO_SNAPSHOT_HOURS: i64 = 2;

/// Demo symbols: (symbol, base price, volatility per step).
const DEMO_SYMBOLS: [(&str, f64, f64); 2] =
    [("BTC-USD", 50_000.0, 0.004), ("ETH-USD", 3_000.0, 0.006)];

/// Demo prediction markets: (slug, market id, symbol, starting probability).
const DEMO_MARKETS: [(&str, &str, &str, f64); 2] = [
    ("demo-btc-above-50k", "demo-btc", "BTC-USD", 0.62),
    ("demo-eth-above-3k", "demo-eth", "ETH-USD", 0.45),
];

/// Account the demo planned orders belong to.
const DEMO_ACCOUNT: &str = "monitor_account";

/// Errors produced while exporting the demo overview.
#[derive(Debug, thiserror::Error)]
pub enum DemoExportError {
    /// The demo overview could not be serialized to JSON.
    #[error("failed to serialize demo overview: {0}")]
    Serialize(#[from] serde_json::Error),
    /// The demo overview could not be written to the target path.
    #[error("failed to write demo overview: {0}")]
    Io(#[from] std::io::Error),
}

/// Deterministic xorshift32 PRNG for reproducible demo data.
struct DemoRng {
    state: u32,
}

impl DemoRng {
    /// Creates a PRNG with the given seed (zero is normalized to one).
    const fn new(seed: u32) -> Self {
        Self { state: seed | 1 }
    }

    /// Returns the next pseudo-random u32.
    fn next_u32(&mut self) -> u32 {
        let mut x = self.state;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.state = x;
        x
    }

    /// Returns a pseudo-random f64 in `[0, 1)`.
    fn next_f64(&mut self) -> f64 {
        f64::from(self.next_u32()) / (f64::from(u32::MAX) + 1.0)
    }
}

/// Builds a [`Money`] value from an f64, rounded to 2 decimal places.
fn demo_money(value: f64, currency: &str) -> Money {
    let amount = Decimal::from_f64_retain(value)
        .map(|d| d.round_dp(2))
        .unwrap_or_default();
    Money::new(amount, currency)
}

/// Generates a deterministic 24-hour price series ending at `reference_time`.
fn generate_price_series(
    symbol: &str,
    base: f64,
    volatility: f64,
    rng: &mut DemoRng,
    reference_time: DateTime<Utc>,
) -> Vec<PricePoint> {
    let start = reference_time - Duration::hours(24);
    let mut price = base;
    let mut high = base;
    let mut low = base;
    let mut points = Vec::with_capacity(DEMO_POINTS);

    for index in 0..DEMO_POINTS {
        let shock = (rng.next_f64() - 0.5) * 2.0 * volatility;
        price *= 1.0 + shock;
        // Gentle mean reversion keeps the walk inside a believable band.
        price = (base - price).mul_add(0.005, price);
        high = high.max(price);
        low = low.min(price);

        points.push(PricePoint {
            symbol: symbol.to_string(),
            last_price: demo_money(price, "USD"),
            bid: None,
            ask: None,
            high_24h: Some(demo_money(high, "USD")),
            low_24h: Some(demo_money(low, "USD")),
            updated_at: start + Duration::minutes(DEMO_STEP_MINUTES * index as i64),
        });
    }
    points
}

/// Generates deterministic prediction snapshots for one market.
///
/// The oracle price tracks the price series at each snapshot time so the
/// derived likelihood bands spread across the range instead of collapsing
/// into a single column.
fn generate_snapshots(
    market: (&str, &str, &str, f64),
    base: f64,
    points: &[PricePoint],
    rng: &mut DemoRng,
    reference_time: DateTime<Utc>,
) -> Vec<PredictionSnapshot> {
    let (slug, market_id, symbol, start_probability) = market;
    let start = reference_time - Duration::hours(24);
    let mut probability = start_probability;
    let mut volume = 400.0;
    let mut snapshots = Vec::with_capacity(DEMO_SNAPSHOTS);

    for index in 0..DEMO_SNAPSHOTS {
        probability = (rng.next_f64() - 0.5).mul_add(0.06, probability);
        probability = probability.clamp(0.05, 0.95);
        volume += rng.next_f64().mul_add(10.0, 25.0);
        let captured_at = start + Duration::hours(DEMO_SNAPSHOT_HOURS * index as i64);
        let oracle = demo_money(price_near(points, captured_at).unwrap_or(base), "USD");
        snapshots.push(PredictionSnapshot {
            market_id: market_id.to_string(),
            slug: slug.to_string(),
            symbol: symbol.to_string(),
            probability,
            oracle_price: Some(oracle),
            volume,
            captured_at,
        });
    }
    snapshots
}

/// Finds the price closest to `time` in a sorted price series.
fn price_near(points: &[PricePoint], time: DateTime<Utc>) -> Option<f64> {
    points
        .iter()
        .min_by_key(|point| (point.updated_at - time).num_seconds().abs())
        .map(|point| point.last_price.amount().to_f64().unwrap_or(0.0))
}

/// Builds the demo planned orders from the latest prices.
fn demo_orders(latest: &[PricePoint]) -> PlannedOrders {
    let mut orders = PlannedOrders::new();
    let mut total_buy = Money::zero("USD");
    let mut total_sell = Money::zero("USD");

    // Buy toward the BTC target, sell down the ETH allocation.
    let plans: [(&str, &str, u32, Decimal, Decimal); 2] = [
        ("BTC-USD", "BUY", 1, dec!(55), dec!(60)),
        ("ETH-USD", "SELL", 2, dec!(45), dec!(40)),
    ];

    for (symbol, direction, lots, current, target) in plans {
        let price = latest
            .iter()
            .find(|point| point.symbol == symbol)
            .map_or_else(|| demo_money(0.0, "USD"), |point| point.last_price.clone());
        let value = Money::new(price.amount() * Decimal::from(lots), "USD");

        let order = PlannedOrder {
            symbol: symbol.to_string(),
            exchange: "SIMULATED".to_string(),
            direction: direction.to_string(),
            lots,
            estimated_price: price.clone(),
            estimated_value: value.clone(),
            current_percent: current,
            target_percent: target,
            account_id: DEMO_ACCOUNT.to_string(),
            reason: Some("Rebalance toward target allocation (demo data)".to_string()),
        };

        if direction == "BUY" {
            if let Some(sum) = total_buy.checked_add(&value) {
                total_buy = sum;
            }
        } else if let Some(sum) = total_sell.checked_add(&value) {
            total_sell = sum;
        }
        orders.add_order(order);
    }

    orders.set_total_buy_value(total_buy);
    orders.set_total_sell_value(total_sell);
    orders
}

/// Builds a fully populated [`MonitoringState`] with deterministic demo data.
///
/// The data covers the 24 hours ending at `reference_time`: 5-minute price
/// points, 2-hour prediction snapshots, likelihood bands derived from the
/// snapshots, and two planned rebalancing orders.
pub async fn generate_demo_state(reference_time: DateTime<Utc>) -> MonitoringState {
    let state = MonitoringState::new();
    let mut rng = DemoRng::new(DEMO_SEED);

    // Price series per symbol.
    let mut series: Vec<(String, Vec<PricePoint>)> = Vec::new();
    for &(symbol, base, volatility) in &DEMO_SYMBOLS {
        let points = generate_price_series(symbol, base, volatility, &mut rng, reference_time);
        for point in &points {
            state.record_price(point.clone()).await;
        }
        series.push((symbol.to_string(), points));
    }

    // Prediction snapshots and the band columns derived from them.
    for &(slug, market_id, symbol, start_probability) in &DEMO_MARKETS {
        let base = DEMO_SYMBOLS
            .iter()
            .find(|&&(name, _, _)| name == symbol)
            .map_or(0.0, |&(_, base, _)| base);
        let points: &[PricePoint] = series
            .iter()
            .find(|(name, _)| name.as_str() == symbol)
            .map_or(&[], |(_, points)| points.as_slice());
        let snapshots = generate_snapshots(
            (slug, market_id, symbol, start_probability),
            base,
            points,
            &mut rng,
            reference_time,
        );

        for (index, snapshot) in snapshots.iter().enumerate() {
            state.push_prediction(snapshot.clone()).await;
            let visible: &[PredictionSnapshot] = &snapshots[..=index];
            let center = price_near(points, snapshot.captured_at).unwrap_or(base);
            let bands = build_likelihood_bands(visible, center, BAND_SPREAD, BAND_COUNT);
            state
                .record_bands_at(symbol, bands, snapshot.captured_at)
                .await;
        }
    }

    // Planned orders from the latest prices.
    let latest: Vec<PricePoint> = series
        .iter()
        .filter_map(|(_, points)| points.last().cloned())
        .collect();
    state.set_orders(demo_orders(&latest)).await;
    state.touch_at(reference_time).await;
    state
}

/// Builds the demo overview payload (same shape as `/api/v1/overview`).
pub async fn generate_demo_overview(reference_time: DateTime<Utc>) -> OverviewResponse {
    OverviewResponse::from_state(&generate_demo_state(reference_time).await).await
}

/// Writes the demo overview JSON to `path`.
///
/// Used by `--monitor-export` to (re)generate `web/data/overview.json`, the
/// static payload served by the GitHub Pages demo.
///
/// # Errors
///
/// Returns [`DemoExportError::Serialize`] if the payload cannot be serialized
/// and [`DemoExportError::Io`] if the file cannot be written.
pub async fn write_demo_overview(
    path: &Path,
    reference_time: DateTime<Utc>,
) -> Result<(), DemoExportError> {
    let json = serde_json::to_string(&generate_demo_overview(reference_time).await)?;
    std::fs::write(path, json)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Fixed reference time so tests are fully deterministic.
    fn reference() -> DateTime<Utc> {
        DateTime::parse_from_rfc3339("2026-12-12T12:00:00Z")
            .map(|dt| dt.with_timezone(&Utc))
            .unwrap()
    }

    #[test]
    fn rng_is_deterministic() {
        let mut a = DemoRng::new(DEMO_SEED);
        let mut b = DemoRng::new(DEMO_SEED);
        for _ in 0..100 {
            assert_eq!(a.next_u32(), b.next_u32());
        }
        let value = DemoRng::new(DEMO_SEED).next_f64();
        assert!((0.0..1.0).contains(&value));
    }

    #[tokio::test]
    async fn demo_state_has_expected_shape() {
        let state = generate_demo_state(reference()).await;

        let prices = state.prices().await;
        assert_eq!(prices.len(), 2);
        for price in &prices {
            assert!(price.high_24h.is_some());
            assert!(price.low_24h.is_some());
        }

        let history = state.all_price_history().await;
        assert_eq!(history["BTC-USD"].len(), DEMO_POINTS);
        assert_eq!(history["ETH-USD"].len(), DEMO_POINTS);

        let predictions = state.predictions().await;
        assert_eq!(predictions["BTC-USD"].len(), DEMO_SNAPSHOTS);
        for snapshots in predictions.values() {
            for snapshot in snapshots {
                assert!(snapshot.probability >= 0.0 && snapshot.probability <= 1.0);
            }
        }

        let bands = state.bands().await;
        let latest = &bands["BTC-USD"];
        assert_ne!(latest.len(), 0);
        let samples: u32 = latest.iter().map(|band| band.samples).sum();
        assert_eq!(samples, u32::try_from(DEMO_SNAPSHOTS).unwrap_or(0));
        for band in latest {
            assert!(band.low < band.high);
            assert!(band.probability >= 0.0 && band.probability <= 1.0);
        }

        let band_history = state.band_history().await;
        assert_eq!(band_history["BTC-USD"].len(), DEMO_SNAPSHOTS);

        let orders = state.orders().await;
        assert_eq!(orders.total_count(), 2);
        assert!(!orders.is_empty());
        assert!(state.updated_at().await.is_some());
    }

    #[tokio::test]
    async fn demo_overview_is_deterministic() {
        let first = serde_json::to_value(generate_demo_overview(reference()).await).unwrap();
        let second = serde_json::to_value(generate_demo_overview(reference()).await).unwrap();
        assert_eq!(first, second);
    }

    #[tokio::test]
    async fn demo_overview_serializes_to_expected_sections() {
        let json = serde_json::to_value(generate_demo_overview(reference()).await).unwrap();
        assert!(json["prices"].is_array());
        assert!(json["history"]["BTC-USD"].is_array());
        assert!(json["predictions"]["ETH-USD"].is_array());
        assert!(json["bands"]["BTC-USD"].is_array());
        assert!(json["band_history"]["BTC-USD"].is_array());
        assert!(json["orders"]["orders"]["monitor_account"].is_array());
        assert!(json["updated_at"].is_string());
    }

    #[tokio::test]
    async fn write_demo_overview_writes_valid_json() {
        let path = std::env::temp_dir().join("trader-bot-demo-overview-test.json");
        write_demo_overview(&path, reference()).await.unwrap();

        let content = std::fs::read_to_string(&path).unwrap();
        let parsed: serde_json::Value = serde_json::from_str(&content).unwrap();
        assert!(parsed["prices"].is_array());

        std::fs::remove_file(&path).unwrap();
    }
}
