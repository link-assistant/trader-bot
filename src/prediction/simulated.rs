//! Simulated prediction-market provider for demos and tests.
//!
//! Holds in-memory markets whose probability and oracle price can be updated
//! at runtime, so the monitoring web view can be exercised without network
//! access (used by `--monitor` with simulated data and by unit tests).

use std::collections::HashMap;
use std::sync::Arc;

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use rust_decimal::Decimal;
use tokio::sync::RwLock;

use super::{
    PredictionError, PredictionMarket, PredictionMarketInfo, PredictionMarketProvider,
    PredictionResult,
};

/// Probability jitter amplitude applied by [`PredictionMarketProvider::advance`].
const JITTER_AMPLITUDE: f64 = 0.03;

/// `(u64::MAX >> 11)` as an exactly-representable f64 (2^53 − 1), used as the
/// jitter unit denominator so the u64 → f64 conversion stays lossless.
const JITTER_UNIT_SCALE: f64 = 9_007_199_254_740_991.0;

/// One simulated market.
#[derive(Debug, Clone)]
struct SimulatedMarket {
    question: String,
    probability: f64,
    strike: Option<Decimal>,
    oracle_price: Option<Decimal>,
    volume: f64,
    close_time: Option<DateTime<Utc>>,
}

/// In-memory prediction provider with mutable state.
#[derive(Debug)]
pub struct SimulatedPredictionProvider {
    info: PredictionMarketInfo,
    markets: Arc<RwLock<HashMap<String, SimulatedMarket>>>,
    /// Deterministic jitter state (xorshift64*).
    jitter_state: Arc<RwLock<u64>>,
}

impl SimulatedPredictionProvider {
    /// Creates an empty simulated provider.
    #[must_use]
    pub fn new() -> Self {
        Self::with_info(PredictionMarketInfo::new(
            "SIMULATED",
            "Simulated Prediction Markets",
            "https://localhost/",
        ))
    }

    /// Creates an empty simulated provider with custom info (e.g. a distinct
    /// venue id for multi-venue tests).
    #[must_use]
    pub fn with_info(info: PredictionMarketInfo) -> Self {
        Self {
            info,
            markets: Arc::new(RwLock::new(HashMap::new())),
            jitter_state: Arc::new(RwLock::new(0x2545_F491_4F46_6DD5)),
        }
    }

    /// Adds or replaces a market with the given slug.
    pub async fn add_market(
        &self,
        slug: impl Into<String>,
        question: impl Into<String>,
        probability: f64,
        oracle_price: Option<Decimal>,
        volume: f64,
    ) {
        self.add_range_market(
            slug,
            question,
            probability,
            None,
            None,
            oracle_price,
            volume,
        )
        .await;
    }

    /// Adds a price-level market: `probability` is read as `P(price > strike)`.
    ///
    /// `strike` is the price threshold the market resolves on; `close_time` is
    /// the resolution horizon used for dashed trend projections (R3).
    #[allow(clippy::too_many_arguments)]
    pub async fn add_range_market(
        &self,
        slug: impl Into<String>,
        question: impl Into<String>,
        probability: f64,
        strike: Option<Decimal>,
        close_time: Option<DateTime<Utc>>,
        oracle_price: Option<Decimal>,
        volume: f64,
    ) {
        let slug = slug.into();
        let market = SimulatedMarket {
            question: question.into(),
            probability: probability.clamp(0.0, 1.0),
            strike,
            oracle_price,
            volume,
            close_time,
        };
        self.markets.write().await.insert(slug, market);
    }

    /// Updates the probability of an existing market.
    ///
    /// Returns false if the market does not exist.
    pub async fn set_probability(&self, slug: &str, probability: f64) -> bool {
        if let Some(market) = self.markets.write().await.get_mut(slug) {
            market.probability = probability.clamp(0.0, 1.0);
            return true;
        }
        false
    }

    /// Updates the oracle price of an existing market.
    ///
    /// Returns false if the market does not exist.
    pub async fn set_oracle_price(&self, slug: &str, price: Decimal) -> bool {
        if let Some(market) = self.markets.write().await.get_mut(slug) {
            market.oracle_price = Some(price);
            return true;
        }
        false
    }

    /// Nudges every market probability by a deterministic pseudo-random
    /// amount in `±amplitude`, keeping each probability inside `0.05..=0.95`.
    ///
    /// Used by the live monitoring loop so simulated stripes actually move
    /// between refreshes. The generator is seeded, so sequences are
    /// reproducible across runs with the same call order.
    pub async fn jitter_probabilities(&self, amplitude: f64) {
        let amplitude = amplitude.clamp(0.0, 0.5);
        let mut markets = self.markets.write().await;
        if markets.is_empty() {
            return;
        }
        let mut state = self.jitter_state.write().await;
        // Iterate in sorted slug order so the jitter sequence is independent
        // of HashMap iteration order (deterministic across processes).
        let mut slugs: Vec<String> = markets.keys().cloned().collect();
        slugs.sort();
        for slug in slugs {
            let Some(market) = markets.get_mut(&slug) else {
                continue;
            };
            // xorshift64* step. The >> 11 shift keeps the value within 53
            // bits, so the u64 → f64 cast is lossless (f64 mantissa is 52
            // bits) even though clippy cannot prove it.
            *state ^= *state >> 12;
            *state ^= *state << 25;
            *state ^= *state >> 27;
            #[allow(clippy::cast_precision_loss)]
            let unit = (state.wrapping_mul(0x2545_F491_4F46_6DD5) >> 11) as f64 / JITTER_UNIT_SCALE;
            let delta = unit.mul_add(2.0 * amplitude, -amplitude);
            market.probability = (market.probability + delta).clamp(0.05, 0.95);
        }
    }

    /// Returns the number of registered markets.
    pub async fn len(&self) -> usize {
        self.markets.read().await.len()
    }

    /// Returns true if no markets are registered.
    pub async fn is_empty(&self) -> bool {
        self.len().await == 0
    }
}

impl Default for SimulatedPredictionProvider {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl PredictionMarketProvider for SimulatedPredictionProvider {
    fn info(&self) -> &PredictionMarketInfo {
        &self.info
    }

    async fn ping(&self) -> PredictionResult<()> {
        Ok(())
    }

    async fn advance(&self) -> PredictionResult<()> {
        self.jitter_probabilities(JITTER_AMPLITUDE).await;
        Ok(())
    }

    async fn get_market(&self, slug: &str) -> PredictionResult<PredictionMarket> {
        let markets = self.markets.read().await;
        let market = markets
            .get(slug)
            .ok_or_else(|| PredictionError::MarketNotFound(slug.to_string()))?;
        Ok(PredictionMarket {
            id: format!("sim-{slug}"),
            slug: slug.to_string(),
            question: market.question.clone(),
            description: None,
            outcome: None,
            probability: market.probability,
            strike: market.strike,
            volume: market.volume,
            liquidity: 0.0,
            created_time: chrono::Utc::now(),
            close_time: market.close_time,
            is_resolved: false,
            oracle_price: market.oracle_price,
            oracle_currency: market.oracle_price.is_some().then_some("USD".to_string()),
            url: format!("https://localhost/market/{slug}"),
            provider: self.info.id.clone(),
        })
    }

    async fn search_markets(
        &self,
        term: &str,
        limit: u32,
    ) -> PredictionResult<Vec<PredictionMarket>> {
        let needle = term.to_lowercase();
        let markets = self.markets.read().await;
        let mut found = Vec::new();
        for (slug, market) in markets.iter() {
            if market.question.to_lowercase().contains(&needle) || slug.contains(&needle) {
                let converted = PredictionMarketProvider::get_market(self, slug).await?;
                found.push(converted);
                if found.len() >= limit as usize {
                    break;
                }
            }
        }
        Ok(found)
    }

    async fn get_probabilities(
        &self,
        market_ids: &[String],
    ) -> PredictionResult<HashMap<String, f64>> {
        let markets = self.markets.read().await;
        let mut result = HashMap::new();
        for id in market_ids {
            let slug = id.strip_prefix("sim-").unwrap_or(id);
            if let Some(market) = markets.get(slug) {
                result.insert(id.clone(), market.probability);
            }
        }
        Ok(result)
    }
}

/// Abramowitz & Stegun 7.1.26 error-function approximation (|error| ≤ 1.5e-7).
fn erf(x: f64) -> f64 {
    const A: [f64; 5] = [
        0.254829592,
        -0.284496736,
        1.421413741,
        -1.453152027,
        1.061405429,
    ];
    const P: f64 = 0.3275911;
    let sign = if x < 0.0 { -1.0 } else { 1.0 };
    let x = x.abs();
    let t = 1.0 / P.mul_add(x, 1.0);
    let poly = t.mul_add(A[4], A[3]);
    let poly = t.mul_add(poly, A[2]);
    let poly = t.mul_add(poly, A[1]);
    let poly = t.mul_add(poly, A[0]);
    let poly = t * poly;
    sign * poly.mul_add(-(-x * x).exp(), 1.0)
}

/// Standard normal cumulative distribution function Φ(z).
fn normal_cdf(z: f64) -> f64 {
    f64::midpoint(1.0, erf(z / f64::sqrt(2.0)))
}

/// Normal survival probability `P(price > strike)`.
///
/// Used to seed simulated/demo strike ladders so the derived price-likelihood
/// distribution is peaked around the mean like a real prediction market,
/// instead of the flat ramp hand-picked probabilities produce.
#[must_use]
pub fn normal_survival(strike: f64, mean: f64, sigma: f64) -> f64 {
    if sigma <= 0.0 {
        return f64::from(strike < mean);
    }
    1.0 - normal_cdf((strike - mean) / sigma)
}

/// Strike offsets (in σ) of the seeded strike ladder.
const LADDER_SIGMA_STEPS: [f64; 9] = [-2.4, -1.8, -1.2, -0.6, 0.0, 0.6, 1.2, 1.8, 2.4];

/// Seeds a ladder of "will SYMBOL be above $X?" markets around `mean`.
///
/// Probabilities come from [`normal_survival`] with σ = `sigma_rel * mean`, so
/// the derived [`RangeDistribution`](crate::prediction::RangeDistribution)
/// sees a peaked survival function. Returns the seeded slugs, in strike order.
pub async fn seed_strike_ladder(
    provider: &SimulatedPredictionProvider,
    symbol: &str,
    mean: f64,
    sigma_rel: f64,
) -> Vec<String> {
    let sigma = mean * sigma_rel;
    let close_time = Utc::now() + chrono::Duration::days(7);
    let mut slugs = Vec::with_capacity(LADDER_SIGMA_STEPS.len());
    for step in LADDER_SIGMA_STEPS {
        let strike = f64::mul_add(step, sigma, mean);
        let slug = format!("{symbol}-above-{}", strike.round() as i64);
        provider
            .add_range_market(
                slug.clone(),
                format!("Will {symbol} be above ${strike:.0} at the end of the month?"),
                normal_survival(strike, mean, sigma),
                Some(Decimal::from_f64_retain(strike).unwrap_or_default()),
                Some(close_time),
                Some(Decimal::from_f64_retain(mean).unwrap_or_default()),
                1_000.0,
            )
            .await;
        slugs.push(slug);
    }
    slugs
}

#[cfg(test)]
mod tests {
    use super::*;
    use rust_decimal_macros::dec;

    #[tokio::test]
    async fn add_and_update_market() {
        let provider = SimulatedPredictionProvider::new();
        provider
            .add_market(
                "btc-50k",
                "Will BTC hit 50k?",
                0.65,
                Some(dec!(47000)),
                5000.0,
            )
            .await;
        assert_eq!(provider.len().await, 1);

        let market = provider.get_market("btc-50k").await.unwrap();
        assert!((market.probability - 0.65).abs() < f64::EPSILON);
        assert_eq!(market.oracle_price, Some(dec!(47000)));

        assert!(provider.set_probability("btc-50k", 0.8).await);
        assert!(provider.set_oracle_price("btc-50k", dec!(48500)).await);
        assert!(!provider.set_probability("missing", 0.1).await);

        let updated = provider.get_market("btc-50k").await.unwrap();
        assert!((updated.probability - 0.8).abs() < f64::EPSILON);
        assert_eq!(updated.oracle_price, Some(dec!(48500)));
    }

    #[tokio::test]
    async fn unknown_market_errors() {
        let provider = SimulatedPredictionProvider::new();
        let err = provider.get_market("nope").await.unwrap_err();
        assert!(matches!(err, PredictionError::MarketNotFound(_)));
    }

    #[tokio::test]
    async fn search_matches_question_and_slug() {
        let provider = SimulatedPredictionProvider::new();
        provider
            .add_market("eth-4k", "Will ETH reach 4k?", 0.4, Some(dec!(3000)), 100.0)
            .await;
        provider
            .add_market("btc-50k", "Will BTC hit 50k?", 0.65, None, 200.0)
            .await;

        let by_question = provider.search_markets("eth", 10).await.unwrap();
        assert_eq!(by_question.len(), 1);
        assert_eq!(by_question[0].slug, "eth-4k");

        let by_slug = provider.search_markets("btc", 10).await.unwrap();
        assert_eq!(by_slug.len(), 1);

        let limited = provider.search_markets("", 1).await.unwrap();
        assert_eq!(limited.len(), 1);
    }

    #[tokio::test]
    async fn batch_probabilities() {
        let provider = SimulatedPredictionProvider::new();
        provider.add_market("a", "Market A?", 0.3, None, 0.0).await;
        let probs = provider
            .get_probabilities(&["sim-a".to_string(), "sim-missing".to_string()])
            .await
            .unwrap();
        assert_eq!(probs.len(), 1);
        assert!((probs["sim-a"] - 0.3).abs() < f64::EPSILON);
    }

    #[tokio::test]
    async fn snapshot_uses_current_state() {
        let provider = SimulatedPredictionProvider::new();
        provider
            .add_market("m1", "Question?", 0.7, Some(dec!(100)), 10.0)
            .await;
        let snapshot = provider.snapshot("m1", "TEST-USD").await.unwrap();
        assert_eq!(snapshot.symbol, "TEST-USD");
        assert!((snapshot.probability - 0.7).abs() < f64::EPSILON);
        assert_eq!(snapshot.oracle_price.map(|m| m.amount()), Some(dec!(100)));
    }

    #[tokio::test]
    async fn range_market_carries_strike_and_close_time() {
        use chrono::TimeZone;
        let provider = SimulatedPredictionProvider::new();
        let close = Utc.with_ymd_and_hms(2026, 12, 31, 0, 0, 0).unwrap();
        provider
            .add_range_market(
                "btc-above-100k",
                "Will BTC be above $100k on Dec 31?",
                0.62,
                Some(dec!(100_000)),
                Some(close),
                None,
                500.0,
            )
            .await;

        let snapshot = provider
            .snapshot("btc-above-100k", "BTC-USD")
            .await
            .unwrap();
        assert_eq!(snapshot.strike, Some(dec!(100_000)));
        assert_eq!(snapshot.close_time, Some(close));
        assert!(snapshot.oracle_price.is_none());
        // Strike-based snapshots feed the survival function directly.
        assert_eq!(snapshot.strike_f64(), Some(100_000.0));
    }

    #[tokio::test]
    async fn jitter_moves_probabilities_and_stays_in_range() {
        let provider = SimulatedPredictionProvider::new();
        provider.add_market("a", "Market A?", 0.5, None, 0.0).await;
        provider.add_market("b", "Market B?", 0.9, None, 0.0).await;

        for _ in 0..20 {
            provider.jitter_probabilities(0.05).await;
        }

        let a = provider.get_market("a").await.unwrap();
        let b = provider.get_market("b").await.unwrap();
        assert!((0.05..=0.95).contains(&a.probability));
        assert!((0.05..=0.95).contains(&b.probability));
        // At least one market should have moved away from its starting value.
        let moved = (a.probability - 0.5).abs() > f64::EPSILON
            || (b.probability - 0.9).abs() > f64::EPSILON;
        assert!(moved);
    }

    #[tokio::test]
    async fn jitter_is_reproducible_for_same_call_sequence() {
        async fn jitter_run() -> (f64, f64) {
            let provider = SimulatedPredictionProvider::new();
            provider.add_market("a", "Market A?", 0.5, None, 0.0).await;
            provider.add_market("b", "Market B?", 0.9, None, 0.0).await;
            for _ in 0..5 {
                provider.jitter_probabilities(0.05).await;
            }
            (
                provider.get_market("a").await.unwrap().probability,
                provider.get_market("b").await.unwrap().probability,
            )
        }
        let first = jitter_run().await;
        let second = jitter_run().await;
        assert!((first.0 - second.0).abs() < f64::EPSILON);
        assert!((first.1 - second.1).abs() < f64::EPSILON);
    }

    #[test]
    fn normal_survival_is_half_at_mean_and_monotonic() {
        let mean = 50_000.0;
        let sigma = 2_500.0;
        let at_mean = normal_survival(mean, mean, sigma);
        assert!((at_mean - 0.5).abs() < 1e-6);
        let lo = normal_survival(44_000.0, mean, sigma);
        let hi = normal_survival(56_000.0, mean, sigma);
        assert!(lo > 0.9, "lo={lo}");
        assert!(hi < 0.02, "hi={hi}");
        assert!(lo > at_mean && at_mean > hi);
    }

    #[test]
    fn normal_survival_degenerates_at_zero_sigma() {
        assert_eq!(normal_survival(99.0, 100.0, 0.0), 1.0);
        assert_eq!(normal_survival(100.0, 100.0, 0.0), 0.0);
    }

    #[tokio::test]
    async fn seed_strike_ladder_creates_peaked_strikes() {
        let provider = SimulatedPredictionProvider::new();
        let slugs = seed_strike_ladder(&provider, "BTC-USD", 50_000.0, 0.05).await;
        assert_eq!(slugs.len(), 9);
        assert_eq!(slugs[0], "BTC-USD-above-44000");
        assert_eq!(slugs[8], "BTC-USD-above-56000");
        let middle = provider.snapshot(&slugs[4], "BTC-USD").await.unwrap();
        assert!((middle.probability - 0.5).abs() < 1e-3);
        let low = provider.snapshot(&slugs[0], "BTC-USD").await.unwrap();
        assert!(low.probability > 0.9);
    }
}
