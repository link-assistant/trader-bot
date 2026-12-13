//! Deterministic demo data for the monitoring web view.
//!
//! Generates a full 24-hour overview (exchange prices, strike-based
//! prediction-market history, likelihood bands, price-range distributions,
//! wallet/positions/placed orders, and planned orders) from a seeded PRNG so
//! the GitHub Pages demo can ship a static `web/data/overview.json` that
//! exercises the exact same rendering path as the live API. The payload is
//! built through [`MonitoringState`] and [`OverviewResponse::from_state`],
//! guaranteeing the demo JSON always matches the live `/api/v1/overview`
//! shape.

use std::path::Path;

use chrono::{DateTime, Duration, TimeZone, Utc};
use rust_decimal::prelude::ToPrimitive;
use rust_decimal::Decimal;
use rust_decimal_macros::dec;

use crate::domain::{
    Money, OrderDirection, OrderStatus, OrderType, PlannedOrder, PlannedOrders, Position, Wallet,
};
use crate::prediction::{
    build_likelihood_bands, build_range_distributions, normal_survival, PredictionSnapshot,
    VenuePricePoint,
};

use super::runner::{BAND_COUNT, BAND_SPREAD, RANGE_BUCKETS};
use super::server::OverviewResponse;
use super::state::{
    DecisionSnapshot, MonitoringState, OrderSnapshot, PositionSnapshot, PricePoint, WalletSnapshot,
};

/// Seed for the demo PRNG (fixed so generated data is reproducible).
const DEMO_SEED: u32 = 0x7c3e_9a11;

/// Number of price points per symbol covering the demo window.
const DEMO_POINTS: usize = 288;

/// Minutes between demo price points (24h / 288 = 5 minutes).
const DEMO_STEP_MINUTES: i64 = 5;

/// Number of prediction snapshots per market (every 2 hours).
const DEMO_SNAPSHOTS: usize = 13;

/// Hours between prediction snapshots.
const DEMO_SNAPSHOT_HOURS: i64 = 2;

/// Days after the reference time the demo markets close (projection horizon).
const DEMO_CLOSE_DAYS: i64 = 7;

/// Demo symbols: (symbol, base price, volatility per step).
const DEMO_SYMBOLS: [(&str, f64, f64); 2] =
    [("BTC-USD", 50_000.0, 0.004), ("ETH-USD", 3_000.0, 0.006)];

/// A demo prediction market: a strike-based "will the price be above $X?"
/// question, so the snapshot probability reads as `P(price > strike)`.
#[derive(Debug, Clone, Copy)]
struct DemoMarket {
    /// URL-friendly market slug.
    slug: &'static str,
    /// Provider-specific market id.
    market_id: &'static str,
    /// Symbol the market is tracked against.
    symbol: &'static str,
    /// Strike price the market resolves on.
    strike: f64,
}

/// Relative σ of the demo distribution (weekly horizon, like real markets).
const DEMO_SIGMA_REL: f64 = 0.05;

/// Demo markets: nine BTC strikes and seven ETH strikes spanning ~±2.4σ
/// (σ = 5%), so the derived price-likelihood distribution is peaked around
/// the mean like a real prediction market (review item 7 / "closer to
/// reality").
const DEMO_MARKETS: [DemoMarket; 16] = [
    DemoMarket {
        slug: "demo-btc-above-44000",
        market_id: "demo-btc-44000",
        symbol: "BTC-USD",
        strike: 44_000.0,
    },
    DemoMarket {
        slug: "demo-btc-above-45500",
        market_id: "demo-btc-45500",
        symbol: "BTC-USD",
        strike: 45_500.0,
    },
    DemoMarket {
        slug: "demo-btc-above-47000",
        market_id: "demo-btc-47000",
        symbol: "BTC-USD",
        strike: 47_000.0,
    },
    DemoMarket {
        slug: "demo-btc-above-48500",
        market_id: "demo-btc-48500",
        symbol: "BTC-USD",
        strike: 48_500.0,
    },
    DemoMarket {
        slug: "demo-btc-above-50000",
        market_id: "demo-btc-50000",
        symbol: "BTC-USD",
        strike: 50_000.0,
    },
    DemoMarket {
        slug: "demo-btc-above-51500",
        market_id: "demo-btc-51500",
        symbol: "BTC-USD",
        strike: 51_500.0,
    },
    DemoMarket {
        slug: "demo-btc-above-53000",
        market_id: "demo-btc-53000",
        symbol: "BTC-USD",
        strike: 53_000.0,
    },
    DemoMarket {
        slug: "demo-btc-above-54500",
        market_id: "demo-btc-54500",
        symbol: "BTC-USD",
        strike: 54_500.0,
    },
    DemoMarket {
        slug: "demo-btc-above-56000",
        market_id: "demo-btc-56000",
        symbol: "BTC-USD",
        strike: 56_000.0,
    },
    DemoMarket {
        slug: "demo-eth-above-2640",
        market_id: "demo-eth-2640",
        symbol: "ETH-USD",
        strike: 2_640.0,
    },
    DemoMarket {
        slug: "demo-eth-above-2760",
        market_id: "demo-eth-2760",
        symbol: "ETH-USD",
        strike: 2_760.0,
    },
    DemoMarket {
        slug: "demo-eth-above-2880",
        market_id: "demo-eth-2880",
        symbol: "ETH-USD",
        strike: 2_880.0,
    },
    DemoMarket {
        slug: "demo-eth-above-3000",
        market_id: "demo-eth-3000",
        symbol: "ETH-USD",
        strike: 3_000.0,
    },
    DemoMarket {
        slug: "demo-eth-above-3120",
        market_id: "demo-eth-3120",
        symbol: "ETH-USD",
        strike: 3_120.0,
    },
    DemoMarket {
        slug: "demo-eth-above-3240",
        market_id: "demo-eth-3240",
        symbol: "ETH-USD",
        strike: 3_240.0,
    },
    DemoMarket {
        slug: "demo-eth-above-3360",
        market_id: "demo-eth-3360",
        symbol: "ETH-USD",
        strike: 3_360.0,
    },
];

/// Base price of a demo symbol (the distribution's mean).
fn demo_mean(symbol: &str) -> f64 {
    DEMO_SYMBOLS
        .iter()
        .find(|(sym, _, _)| *sym == symbol)
        .map_or(0.0, |&(_, base, _)| base)
}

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

/// Fixed reference time for `--monitor-export`.
///
/// The demo payload is generated against this timestamp so the committed
/// `web/data/overview.json` is byte-for-byte reproducible; a test asserts the
/// committed file matches the regenerated output.
#[must_use]
pub fn export_reference_time() -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 12, 12, 12, 0, 0).unwrap()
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

/// Generates deterministic prediction snapshots for one strike-based market.
///
/// The strike is fixed; the probability random-walks around its starting
/// value. `close_time` is the projection horizon (R3) for the dashed
/// trend-line continuation. `provider` tags the venue that would list the
/// market (snapshot provenance, REQ-005).
fn generate_snapshots(
    market: &DemoMarket,
    provider: &str,
    rng: &mut DemoRng,
    reference_time: DateTime<Utc>,
) -> Vec<PredictionSnapshot> {
    let start = reference_time - Duration::hours(24);
    let mean = demo_mean(market.symbol);
    let mut probability = normal_survival(market.strike, mean, mean * DEMO_SIGMA_REL);
    let mut volume = 400.0;
    let mut snapshots = Vec::with_capacity(DEMO_SNAPSHOTS);

    for index in 0..DEMO_SNAPSHOTS {
        probability = (rng.next_f64() - 0.5).mul_add(0.06, probability);
        probability = probability.clamp(0.05, 0.95);
        volume += rng.next_f64().mul_add(10.0, 25.0);
        let captured_at = start + Duration::hours(DEMO_SNAPSHOT_HOURS * index as i64);
        snapshots.push(PredictionSnapshot {
            market_id: market.market_id.to_string(),
            slug: market.slug.to_string(),
            symbol: market.symbol.to_string(),
            probability,
            strike: Some(Decimal::from_f64_retain(market.strike).unwrap_or_default()),
            oracle_price: None,
            volume,
            close_time: Some(reference_time + Duration::days(DEMO_CLOSE_DAYS)),
            captured_at,
            provider: provider.to_string(),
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

/// Builds the demo strategy decision log (REQ-023): one entry per planned
/// rebalance action, with the reason it was taken.
fn demo_decisions(decided_at: DateTime<Utc>) -> Vec<DecisionSnapshot> {
    let plans: [(&str, OrderDirection, u32, Decimal, Decimal); 2] = [
        ("BTC-USD", OrderDirection::Buy, 1, dec!(55), dec!(60)),
        ("ETH-USD", OrderDirection::Sell, 2, dec!(45), dec!(40)),
    ];

    plans
        .iter()
        .enumerate()
        .map(|(index, (symbol, direction, lots, current, target))| {
            let drift = (target - current).to_f64().unwrap_or(0.0);
            let label = if direction == &OrderDirection::Buy {
                "buy"
            } else {
                "sell"
            };
            DecisionSnapshot {
                symbol: (*symbol).to_string(),
                exchange: "SIMULATED".to_string(),
                direction: *direction,
                lots: *lots,
                reason: format!(
                    "{label} {lots} lot(s) of {symbol} on SIMULATED: allocation drifts from {current}% to {target}% ({drift:+.2} pp, priority #{priority}), demo data",
                    priority = index + 1
                ),
                decided_at: decided_at - Duration::minutes(5),
            }
        })
        .collect()
}

/// Builds the demo wallet (R6) from the latest prices.
fn demo_wallet(latest: &[PricePoint]) -> Wallet {
    let mut wallet = Wallet::with_cash("USD", Money::new(dec!(60_000), "USD"));

    // One position per demo symbol, held at a believable average cost.
    let holdings: [(&str, Decimal, f64); 2] = [
        ("BTC-USD", dec!(1.5), 48_500.0),
        ("ETH-USD", dec!(20), 2_950.0),
    ];
    for (symbol, quantity, average_cost) in holdings {
        let price = latest
            .iter()
            .find(|point| point.symbol == symbol)
            .map_or_else(|| demo_money(0.0, "USD"), |point| point.last_price.clone());
        let position = Position::builder(symbol, "SIMULATED")
            .quantity(quantity)
            .lot_size(1)
            .current_price(price)
            .average_cost(demo_money(average_cost, "USD"))
            .build();
        wallet.add_position(position);
    }

    wallet
}

/// Builds the demo position snapshots (R6) from a wallet.
fn demo_positions(wallet: &Wallet, updated_at: DateTime<Utc>) -> Vec<PositionSnapshot> {
    wallet
        .positions()
        .iter()
        .map(|position| PositionSnapshot::from_position(position, updated_at))
        .collect()
}

/// Builds the demo placed-order history (R6): one filled buy, one partially
/// filled sell and one submitted buy, with deterministic timestamps.
fn demo_trades(latest: &[PricePoint], updated_at: DateTime<Utc>) -> Vec<OrderSnapshot> {
    let fill_price = |symbol: &str| {
        latest
            .iter()
            .find(|point| point.symbol == symbol)
            .and_then(|point| point.last_price.amount().to_f64())
    };

    vec![
        OrderSnapshot {
            id: "demo-order-1".to_string(),
            symbol: "BTC-USD".to_string(),
            exchange: "SIMULATED".to_string(),
            direction: OrderDirection::Buy,
            order_type: OrderType::Market,
            quantity_lots: 1,
            filled_lots: 1,
            status: OrderStatus::Filled,
            average_fill_price: fill_price("BTC-USD"),
            created_at: updated_at - Duration::minutes(30),
            updated_at: updated_at - Duration::minutes(28),
        },
        OrderSnapshot {
            id: "demo-order-2".to_string(),
            symbol: "ETH-USD".to_string(),
            exchange: "SIMULATED".to_string(),
            direction: OrderDirection::Sell,
            order_type: OrderType::Limit,
            quantity_lots: 2,
            filled_lots: 1,
            status: OrderStatus::PartiallyFilled,
            average_fill_price: fill_price("ETH-USD"),
            created_at: updated_at - Duration::minutes(15),
            updated_at: updated_at - Duration::minutes(5),
        },
        OrderSnapshot {
            id: "demo-order-3".to_string(),
            symbol: "BTC-USD".to_string(),
            exchange: "SIMULATED".to_string(),
            direction: OrderDirection::Buy,
            order_type: OrderType::Market,
            quantity_lots: 1,
            filled_lots: 0,
            status: OrderStatus::Submitted,
            average_fill_price: None,
            created_at: updated_at - Duration::minutes(2),
            updated_at: updated_at - Duration::minutes(2),
        },
    ]
}

/// Builds a fully populated [`MonitoringState`] with deterministic demo data.
///
/// The data covers the 24 hours ending at `reference_time`: 5-minute price
/// points, 2-hour strike-based prediction snapshots (four markets per
/// symbol), likelihood bands derived from the snapshots, price-range
/// distributions (R4), and the bot-monitoring view (R6): wallet, positions,
/// placed orders, plus two planned rebalancing orders.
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

    // Strike-based prediction snapshots per symbol, the stripe columns derived
    // from them, and the R4 price-range distributions. Alternate demo venues
    // so the multi-venue provenance UI (REQ-005 / REQ-018) has data.
    state
        .set_venues(vec!["MANIFOLD".to_string(), "POLYMARKET".to_string()])
        .await;
    for &(symbol, base, _) in &DEMO_SYMBOLS {
        let points: &[PricePoint] = series
            .iter()
            .find(|(name, _)| name == symbol)
            .map_or(&[], |(_, points)| points.as_slice());

        let mut snapshots: Vec<PredictionSnapshot> = Vec::new();
        let mut venue_candidates: Vec<(f64, Vec<PredictionSnapshot>)> = Vec::new();
        for (index, market) in DEMO_MARKETS.iter().enumerate() {
            if market.symbol != symbol {
                continue;
            }
            let provider = if index % 2 == 0 {
                "MANIFOLD"
            } else {
                "POLYMARKET"
            };
            let generated = generate_snapshots(market, provider, &mut rng, reference_time);
            venue_candidates.push(((market.strike - base).abs(), generated.clone()));
            snapshots.extend(generated);
        }
        // Interleave markets by capture time so the history reads chronologically.
        snapshots.sort_by_key(|snapshot| snapshot.captured_at);

        for snapshot in &snapshots {
            state.push_prediction(snapshot.clone()).await;
        }

        // Venue-provided time+price history (REQ-013): the two demo markets
        // closest to the spot price, each tagged with its venue — the overlay
        // the chart draws behind the exchange series.
        venue_candidates
            .sort_by(|(a, _), (b, _)| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        let mut venue_points = Vec::new();
        for (_, market_snapshots) in venue_candidates.into_iter().take(2) {
            for snapshot in &market_snapshots {
                venue_points.push(VenuePricePoint {
                    timestamp: snapshot.captured_at,
                    price: snapshot.probability,
                    provider: snapshot.provider.clone(),
                });
            }
        }
        state.record_venue_history(symbol, venue_points).await;

        // One stripe column per distinct capture cutoff.
        let mut cutoffs: Vec<DateTime<Utc>> = snapshots
            .iter()
            .map(|snapshot| snapshot.captured_at)
            .collect();
        cutoffs.sort();
        cutoffs.dedup();
        for cutoff in cutoffs {
            let visible: Vec<PredictionSnapshot> = snapshots
                .iter()
                .filter(|snapshot| snapshot.captured_at <= cutoff)
                .cloned()
                .collect();
            let center = price_near(points, cutoff).unwrap_or(base);
            let bands = build_likelihood_bands(&visible, center, BAND_SPREAD, BAND_COUNT);
            state.record_bands_at(symbol, bands, cutoff).await;
        }

        // R4: price-range distribution from every snapshot.
        for distribution in build_range_distributions(&snapshots, RANGE_BUCKETS) {
            state.record_range(distribution).await;
        }
    }

    // Planned orders from the latest prices, plus the strategy decision log
    // (REQ-023) recording why each rebalance action was taken.
    let latest: Vec<PricePoint> = series
        .iter()
        .filter_map(|(_, points)| points.last().cloned())
        .collect();
    state.set_orders(demo_orders(&latest)).await;
    state.set_decisions(demo_decisions(reference_time)).await;

    // Bot-monitoring view (R6): wallet, positions and placed orders.
    let wallet = demo_wallet(&latest);
    let positions = demo_positions(&wallet, reference_time);
    state
        .set_wallet(WalletSnapshot::from_wallet(&wallet, reference_time))
        .await;
    state.set_positions(positions).await;
    state.set_trades(demo_trades(&latest, reference_time)).await;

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
        export_reference_time()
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

        // Nine BTC strikes and seven ETH strikes per symbol.
        let predictions = state.predictions().await;
        assert_eq!(predictions["BTC-USD"].len(), 9 * DEMO_SNAPSHOTS);
        assert_eq!(predictions["ETH-USD"].len(), 7 * DEMO_SNAPSHOTS);
        for snapshots in predictions.values() {
            for snapshot in snapshots {
                assert!(snapshot.probability >= 0.0 && snapshot.probability <= 1.0);
                assert!(snapshot.strike.is_some());
                assert!(snapshot.close_time.is_some());
            }
        }

        let bands = state.bands().await;
        let latest = &bands["BTC-USD"];
        // Stripes tile the whole range, not just the strike columns.
        assert!(latest.len() >= 4);
        for band in latest {
            assert!(band.low < band.high);
            assert!(band.probability > 0.0 && band.probability <= 1.0);
        }

        let band_history = state.band_history().await;
        assert_eq!(band_history["BTC-USD"].len(), DEMO_SNAPSHOTS);

        // R4: price-range distributions carry the full likelihood mass.
        let ranges = state.ranges().await;
        for symbol in ["BTC-USD", "ETH-USD"] {
            let distribution = &ranges[symbol];
            assert_ne!(distribution.buckets.len(), 0);
            let total: f64 = distribution.buckets.iter().map(|b| b.probability).sum();
            assert!(
                (total - 1.0).abs() < 1e-6,
                "range mass must sum to 1, got {total}"
            );
        }

        // R6: bot-monitoring view.
        let wallet = state.wallet().await.unwrap();
        assert_eq!(wallet.position_count, 2);
        assert_eq!(state.positions().await.len(), 2);
        assert_eq!(state.trades().await.len(), 3);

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
        assert!(json["ranges"]["BTC-USD"].is_object());
        assert!(json["orders"]["orders"]["monitor_account"].is_array());
        assert!(json["wallet"].is_object());
        assert!(json["positions"].is_array());
        assert!(json["trades"].is_array());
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

    #[tokio::test]
    async fn committed_demo_file_matches_generator() {
        let committed = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/web/data/overview.json"
        ))
        .unwrap();
        let regenerated =
            serde_json::to_string(&generate_demo_overview(export_reference_time()).await).unwrap();
        assert_eq!(
            committed, regenerated,
            "web/data/overview.json is stale — regenerate it with `--monitor-export web/data/overview.json`"
        );
    }
}
