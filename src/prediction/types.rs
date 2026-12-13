//! Prediction-market related types.
//!
//! These types model markets where traders bet on the outcome of future
//! events (elections, price levels, sports, ...). The probabilities quoted by
//! such markets are used by the monitoring web view to draw likelihood
//! stripes over the price chart (see issue #14).
//!
//! Price-level markets ("Will BTC be above $100,000 on date D?") are treated
//! as samples of the survival function `S(s) = P(price > s)` at the market's
//! strike price. [`RangeDistribution`] buckets that survival function into
//! price ranges — the "likely ranges" the issue asks for — and derives
//! percentiles used for the min/max price-at-time overlays (R4).

use std::cmp::Ordering;
use std::collections::BTreeMap;

use chrono::{DateTime, Utc};
use rust_decimal::prelude::ToPrimitive;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};

use crate::domain::Money;

/// Static information about a prediction-market provider.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PredictionMarketInfo {
    /// Unique provider identifier (e.g., "MANIFOLD").
    pub id: String,
    /// Human-readable provider name.
    pub name: String,
    /// Base URL of the provider API.
    pub url: String,
}

impl PredictionMarketInfo {
    /// Creates a new provider info record.
    #[must_use]
    pub fn new(id: impl Into<String>, name: impl Into<String>, url: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            url: url.into(),
        }
    }
}

/// A single prediction market with its current likelihood.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PredictionMarket {
    /// Provider-specific market identifier.
    pub id: String,
    /// URL-friendly market slug.
    pub slug: String,
    /// The question the market resolves.
    pub question: String,
    /// Optional longer description.
    pub description: Option<String>,
    /// Outcome label ("Yes"/"No" for binary markets, a ticker for price markets).
    pub outcome: Option<String>,
    /// Likelihood of the outcome, in the range `0.0..=1.0`.
    pub probability: f64,
    /// Strike price for price-level markets ("Will BTC be above $100k?"),
    /// if the venue exposes one or it can be derived from the question.
    pub strike: Option<Decimal>,
    /// Trading volume in USD.
    pub volume: f64,
    /// Available liquidity in USD.
    pub liquidity: f64,
    /// When the market was created.
    pub created_time: DateTime<Utc>,
    /// When the market closes, if known.
    pub close_time: Option<DateTime<Utc>>,
    /// Whether the market has been resolved.
    pub is_resolved: bool,
    /// Oracle price for price/perpetual markets, if provided by the provider.
    pub oracle_price: Option<Decimal>,
    /// Currency of the oracle price, if any.
    pub oracle_currency: Option<String>,
    /// Public URL of the market on the provider website.
    pub url: String,
    /// Provider that lists this market.
    pub provider: String,
}

impl PredictionMarket {
    /// Returns the probability clamped into the `0.0..=1.0` range.
    #[must_use]
    pub fn clamped_probability(&self) -> f64 {
        self.probability.clamp(0.0, 1.0)
    }
}

/// A point-in-time snapshot of one prediction market, stored for the chart.
///
/// Snapshots are appended over time so the web view can draw a column of
/// blue stripes whose opacity reflects the likelihood at each moment.
///
/// For price-level markets, `strike` is the price threshold the market
/// resolves on; the snapshot probability is read as `P(price > strike)`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PredictionSnapshot {
    /// Provider-specific market identifier.
    pub market_id: String,
    /// URL-friendly market slug.
    pub slug: String,
    /// Symbol this market is tracked against (e.g., "BTC-USD").
    pub symbol: String,
    /// Likelihood of the outcome, in the range `0.0..=1.0`.
    pub probability: f64,
    /// Strike price for price-level markets, if the market resolves on one.
    pub strike: Option<Decimal>,
    /// Oracle price at capture time, if the market exposes one.
    pub oracle_price: Option<Money>,
    /// Trading volume in USD at capture time.
    pub volume: f64,
    /// When the market closes, if known — the projection horizon (R3).
    pub close_time: Option<DateTime<Utc>>,
    /// When the snapshot was captured.
    pub captured_at: DateTime<Utc>,
    /// Identifier of the prediction venue that produced this snapshot
    /// (e.g. "MANIFOLD", "POLYMARKET", "SIMULATED") — the cross-venue
    /// provenance for the multi-venue range derivation (REQ-005).
    pub provider: String,
}

/// A venue-provided time+price history point (REQ-013).
///
/// Prediction venues expose their own price time series (Polymarket's CLOB
/// price history, Manifold's oracle feed). These points are the raw
/// time+price data the monitoring view consumes alongside the exchange
/// candles — not derived from snapshots.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VenuePricePoint {
    /// When the price was observed by the venue.
    pub timestamp: DateTime<Utc>,
    /// The observed price (probability for binary markets, oracle price
    /// for oracle feeds).
    pub price: f64,
    /// Identifier of the venue that observed the price (e.g. "MANIFOLD",
    /// "POLYMARKET") — provenance for the multi-venue history overlay
    /// (REQ-013 / REQ-005).
    pub provider: String,
}

impl PredictionSnapshot {
    /// Returns the strike price as `f64`, falling back to the oracle price.
    #[must_use]
    pub fn strike_f64(&self) -> Option<f64> {
        let strike = self
            .strike
            .or_else(|| self.oracle_price.as_ref().map(Money::amount))?;
        let value = strike.to_f64()?;
        (value > 0.0).then_some(value)
    }
}

/// A price-range bucket with its likelihood mass.
///
/// Buckets tile the price axis; `probability` is the share of the predicted
/// price distribution that falls inside `[low, high)`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RangeBucket {
    /// Lower edge of the price range.
    pub low: f64,
    /// Upper edge of the price range.
    pub high: f64,
    /// Likelihood mass assigned to the bucket, in the range `0.0..=1.0`.
    pub probability: f64,
    /// Number of snapshots whose strike falls into this bucket.
    pub samples: u32,
}

/// Quantiles of the predicted price distribution (R4 min/max overlays).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct PricePercentiles {
    /// 10th percentile of the predicted price.
    pub p10: f64,
    /// First quartile (25th percentile) of the predicted price.
    pub q1: f64,
    /// Third quartile (75th percentile) of the predicted price.
    pub q3: f64,
    /// 90th percentile of the predicted price.
    pub p90: f64,
}

/// A price-likelihood distribution derived from prediction markets.
///
/// Built from strike-based snapshots per symbol (case study S1): each market
/// contributes one sample of the survival function `S(s) = P(price > s)`;
/// consecutive strikes are differenced into bucket masses and the tails are
/// closed by extrapolation, so binary "above $X" markets contribute fully.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RangeDistribution {
    /// Symbol this distribution belongs to (e.g., "BTC-USD").
    pub symbol: String,
    /// Buckets tiling the predicted price range, sorted by `low`.
    pub buckets: Vec<RangeBucket>,
    /// Quantiles of the distribution.
    pub percentiles: PricePercentiles,
    /// When the underlying snapshots were captured.
    pub captured_at: DateTime<Utc>,
}

/// A likelihood band used to render horizontal price stripes.
///
/// The monitoring layer groups snapshots into bands around the current
/// price; the web view renders each band as a blue stripe whose opacity
/// encodes the probability.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LikelihoodBand {
    /// Lower edge of the price band.
    pub low: f64,
    /// Upper edge of the price band.
    pub high: f64,
    /// Likelihood assigned to the band, in the range `0.0..=1.0`.
    pub probability: f64,
    /// Number of snapshots aggregated into this band.
    pub samples: u32,
}

/// Default relative padding of the distribution support around the strikes.
const SUPPORT_PAD: f64 = 0.05;

/// Sorted `(strike, probability)` samples of the survival function.
type SurvivalSamples = (Vec<f64>, Vec<f64>);

/// Extracts strike-based survival samples from snapshots, sorted by strike.
///
/// Duplicate strikes are averaged; the resulting sequence is forced to be
/// non-increasing (a survival function cannot rise with price).
fn survival_samples<'a>(
    snapshots: impl IntoIterator<Item = &'a PredictionSnapshot>,
) -> SurvivalSamples {
    let mut samples: Vec<(f64, f64)> = Vec::new();
    for snapshot in snapshots {
        let Some(strike) = snapshot.strike_f64() else {
            continue;
        };
        samples.push((strike, snapshot.probability.clamp(0.0, 1.0)));
    }
    samples.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(Ordering::Equal));

    let mut strikes: Vec<f64> = Vec::with_capacity(samples.len());
    let mut sums: Vec<f64> = Vec::with_capacity(samples.len());
    let mut counts: Vec<u32> = Vec::with_capacity(samples.len());
    for (strike, probability) in samples {
        match strikes.binary_search_by(|s| s.partial_cmp(&strike).unwrap_or(Ordering::Equal)) {
            Ok(index) => {
                sums[index] += probability;
                counts[index] += 1;
            }
            Err(index) => {
                strikes.insert(index, strike);
                sums.insert(index, probability);
                counts.insert(index, 1);
            }
        }
    }

    let mut probs: Vec<f64> = sums
        .iter()
        .zip(&counts)
        .map(|(sum, count)| sum / f64::from(*count))
        .collect();
    // Enforce non-increasing survival probabilities from the top down.
    for index in (1..probs.len()).rev() {
        probs[index - 1] = probs[index - 1].max(probs[index]);
    }
    (strikes, probs)
}

/// Piecewise-linear survival function `S(s) = P(price > s)`.
///
/// Below the lowest strike the function extrapolates linearly to 1 at
/// `low * (1 - SUPPORT_PAD)`; above the highest strike it decays linearly to
/// 0 at `high * (1 + SUPPORT_PAD)`. Outside the padded support it is clamped.
fn survival_at(strikes: &[f64], probs: &[f64], s: f64) -> f64 {
    let (Some(&lo), Some(&hi)) = (strikes.first(), strikes.last()) else {
        return 0.0;
    };
    let pad_lo = lo * (1.0 - SUPPORT_PAD);
    let pad_hi = hi * (1.0 + SUPPORT_PAD);

    if s <= pad_lo {
        return 1.0;
    }
    if s >= pad_hi {
        return 0.0;
    }
    if s <= lo {
        let span = lo - pad_lo;
        if span <= 0.0 {
            return probs[0];
        }
        let t = (s - pad_lo) / span;
        return probs[0].mul_add(t, 1.0 - t);
    }
    if s >= hi {
        let span = pad_hi - hi;
        if span <= 0.0 {
            return *probs.last().unwrap_or(&0.0);
        }
        let tail = probs[strikes.len() - 1];
        return tail * (pad_hi - s) / span;
    }

    // Linear interpolation between the two surrounding strikes.
    let index = strikes
        .partition_point(|&strike| strike <= s)
        .saturating_sub(1)
        .min(strikes.len().saturating_sub(2));
    let (Some(&s0), Some(&s1)) = (strikes.get(index), strikes.get(index + 1)) else {
        return 0.0;
    };
    let (Some(&p0), Some(&p1)) = (probs.get(index), probs.get(index + 1)) else {
        return 0.0;
    };
    let span = s1 - s0;
    if span <= 0.0 {
        return p0;
    }
    let t = (s - s0) / span;
    t.mul_add(p1 - p0, p0)
}

/// Builds the likely-range distribution for each symbol in the snapshots.
///
/// `bucket_count` equal-width buckets tile `[min_strike * 0.95,
/// max_strike * 1.05]` per symbol; bucket mass is the drop of the survival
/// function across the bucket. Returns one [`RangeDistribution`] per symbol,
/// sorted by symbol name.
#[must_use]
pub fn build_range_distributions(
    snapshots: &[PredictionSnapshot],
    bucket_count: usize,
) -> Vec<RangeDistribution> {
    let bucket_count = bucket_count.max(1);

    let mut by_symbol: BTreeMap<&str, Vec<&PredictionSnapshot>> = BTreeMap::new();
    for snapshot in snapshots {
        by_symbol
            .entry(snapshot.symbol.as_str())
            .or_default()
            .push(snapshot);
    }

    let mut distributions: Vec<RangeDistribution> = Vec::new();
    for (symbol, group) in by_symbol {
        let (strikes, probs) = survival_samples(group.iter().copied());
        if strikes.is_empty() {
            continue;
        }
        let lo = strikes[0] * (1.0 - SUPPORT_PAD);
        let hi = strikes[strikes.len() - 1] * (1.0 + SUPPORT_PAD);
        if lo >= hi || hi <= 0.0 {
            continue;
        }

        let width = (hi - lo) / f64::from(bucket_count as u32);
        let mut buckets: Vec<RangeBucket> = Vec::with_capacity(bucket_count);
        for index in 0..bucket_count {
            let low = width.mul_add(f64::from(index as u32), lo);
            let high = width.mul_add(f64::from((index + 1) as u32), lo);
            let mass =
                (survival_at(&strikes, &probs, low) - survival_at(&strikes, &probs, high)).max(0.0);
            let samples = group
                .iter()
                .filter(|snapshot| {
                    snapshot
                        .strike_f64()
                        .is_some_and(|strike| (low..high).contains(&strike))
                })
                .count();
            buckets.push(RangeBucket {
                low,
                high,
                probability: mass,
                samples: u32::try_from(samples).unwrap_or(u32::MAX),
            });
        }

        // Normalize masses so the distribution sums to 1.
        let total: f64 = buckets.iter().map(|bucket| bucket.probability).sum();
        if total > 0.0 {
            for bucket in &mut buckets {
                bucket.probability /= total;
            }
        }

        let percentiles = PricePercentiles {
            p10: quantile(&strikes, &probs, 0.10),
            q1: quantile(&strikes, &probs, 0.25),
            q3: quantile(&strikes, &probs, 0.75),
            p90: quantile(&strikes, &probs, 0.90),
        };
        let captured_at = group
            .iter()
            .map(|snapshot| snapshot.captured_at)
            .max()
            .unwrap_or_else(Utc::now);

        distributions.push(RangeDistribution {
            symbol: symbol.to_string(),
            buckets,
            percentiles,
            captured_at,
        });
    }
    distributions
}

/// Quantile of the predicted price distribution: the price `s` with
/// `P(price <= s) == q`, from the piecewise-linear survival function.
fn quantile(strikes: &[f64], probs: &[f64], q: f64) -> f64 {
    let (Some(&lo), Some(&hi)) = (strikes.first(), strikes.last()) else {
        return 0.0;
    };
    let pad_lo = lo * (1.0 - SUPPORT_PAD);
    let pad_hi = hi * (1.0 + SUPPORT_PAD);
    let target = q.clamp(0.0, 1.0); // CDF value: F(s) = 1 - S(s)

    // Walk the knots (pad_lo, lo, strikes..., hi, pad_hi) with CDF values.
    let mut prev_s = pad_lo;
    let mut prev_f = 0.0; // S(pad_lo) = 1 → F = 0
    for (index, &strike) in strikes.iter().enumerate() {
        let f = 1.0 - probs[index];
        if f >= target {
            let span = strike - prev_s;
            if span <= 0.0 || (f - prev_f).abs() < f64::EPSILON {
                return strike;
            }
            let t = (target - prev_f) / (f - prev_f);
            return span.mul_add(t, prev_s);
        }
        prev_s = strike;
        prev_f = f;
    }
    // Target lies in the upper tail: F rises from prev_f up to 1 at pad_hi.
    let span = pad_hi - prev_s;
    if prev_f >= target || span <= 0.0 {
        return pad_hi;
    }
    let t = (target - prev_f) / (1.0 - prev_f);
    span.mul_add(t, prev_s)
}

/// Builds likelihood bands from prediction snapshots around a center price.
///
/// Snapshots contribute their strike price (falling back to the oracle price)
/// as samples of `P(price > strike)`; bands are the `band_count` equal-width
/// ranges between `center * (1 - spread)` and `center * (1 + spread)`, and a
/// band's probability is the drop of the survival function across it — the
/// share of the predicted-price distribution inside the band. Only bands
/// carrying distribution mass are returned, so binary "above $X" markets
/// contribute stripes across the whole range, not just at their strike.
#[must_use]
pub fn build_likelihood_bands(
    snapshots: &[PredictionSnapshot],
    center: f64,
    spread: f64,
    band_count: usize,
) -> Vec<LikelihoodBand> {
    let band_count = band_count.max(1);
    let spread = spread.clamp(0.0, 1.0);
    let lo = center * (1.0 - spread);
    let hi = center * (1.0 + spread);
    if lo >= hi || center <= 0.0 {
        return Vec::new();
    }

    let (strikes, probs) = survival_samples(snapshots.iter());
    if strikes.is_empty() {
        return Vec::new();
    }

    let width = (hi - lo) / f64::from(band_count as u32);
    (0..band_count)
        .map(|index| {
            let low = width.mul_add(f64::from(index as u32), lo);
            let high = width.mul_add(f64::from((index + 1) as u32), lo);
            let mass =
                (survival_at(&strikes, &probs, low) - survival_at(&strikes, &probs, high)).max(0.0);
            let samples = snapshots
                .iter()
                .filter(|snapshot| {
                    snapshot
                        .strike_f64()
                        .is_some_and(|strike| (low..high).contains(&strike))
                })
                .count();
            LikelihoodBand {
                low,
                high,
                probability: mass.clamp(0.0, 1.0),
                samples: u32::try_from(samples).unwrap_or(u32::MAX),
            }
        })
        .filter(|band| band.probability > 0.0)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    fn snapshot(
        slug: &str,
        symbol: &str,
        probability: f64,
        price: Option<f64>,
    ) -> PredictionSnapshot {
        PredictionSnapshot {
            market_id: format!("id-{slug}"),
            slug: slug.to_string(),
            symbol: symbol.to_string(),
            probability,
            strike: price.map(|p| Decimal::try_from(p).unwrap()),
            oracle_price: price.map(|p| Money::new(Decimal::try_from(p).unwrap(), "USD")),
            volume: 1000.0,
            close_time: None,
            captured_at: Utc.with_ymd_and_hms(2026, 12, 12, 0, 0, 0).unwrap(),
            provider: "TEST".to_string(),
        }
    }

    #[test]
    fn bands_are_built_from_snapshot_prices() {
        let snapshots = vec![
            snapshot("m1", "BTC-USD", 0.9, Some(99_000.0)),
            snapshot("m2", "BTC-USD", 0.7, Some(100_500.0)),
            snapshot("m3", "BTC-USD", 0.5, Some(101_000.0)),
        ];
        let bands = build_likelihood_bands(&snapshots, 100_000.0, 0.05, 4);
        assert_ne!(bands.len(), 0);
        for band in &bands {
            assert!(band.probability >= 0.0 && band.probability <= 1.0);
            assert!(band.low < band.high);
            // Bands carry distribution mass; strikes inside the band are counted.
            assert!(band.probability > 0.0);
        }
        // Mass is spread across the range, not concentrated at the strikes.
        let total: f64 = bands.iter().map(|band| band.probability).sum();
        assert!(
            total > 0.5,
            "bands should carry most of the mass, got {total}"
        );
    }

    #[test]
    fn bands_are_empty_for_degenerate_inputs() {
        let snapshots = vec![snapshot("m1", "BTC-USD", 0.5, Some(100.0))];
        assert_eq!(build_likelihood_bands(&snapshots, 0.0, 0.05, 4).len(), 0);
        assert_eq!(build_likelihood_bands(&snapshots, 100.0, 0.0, 4).len(), 0);
    }

    #[test]
    fn binary_markets_contribute_to_range_distribution() {
        // Two "will BTC be above $X" markets, no oracle prices anywhere.
        let snapshots = vec![
            snapshot("above-95k", "BTC-USD", 0.85, Some(95_000.0)),
            snapshot("above-105k", "BTC-USD", 0.30, Some(105_000.0)),
        ];
        let distributions = build_range_distributions(&snapshots, 8);
        assert_eq!(distributions.len(), 1);
        let distribution = distributions.first().unwrap();
        assert_eq!(distribution.symbol, "BTC-USD");
        assert_eq!(distribution.buckets.len(), 8);

        let total: f64 = distribution
            .buckets
            .iter()
            .map(|bucket| bucket.probability)
            .sum();
        assert!(
            (total - 1.0).abs() < 1e-9,
            "mass must sum to 1, got {total}"
        );

        // Mass must concentrate between the two strikes: buckets overlapping
        // the [95k, 105k] interval carry the majority of the mass.
        let middle: f64 = distribution
            .buckets
            .iter()
            .filter(|bucket| bucket.high > 95_000.0 && bucket.low < 105_000.0)
            .map(|bucket| bucket.probability)
            .sum();
        assert!(middle > 0.5, "middle mass should dominate, got {middle}");
    }

    #[test]
    fn binary_markets_contribute_stripes_across_the_range() {
        // Two "will BTC be above $X" markets: strikes only, no oracle prices.
        let snapshots = vec![
            PredictionSnapshot {
                market_id: "above-95k".to_string(),
                slug: "above-95k".to_string(),
                symbol: "BTC-USD".to_string(),
                probability: 0.85,
                strike: Some(Decimal::try_from(95_000.0).unwrap()),
                oracle_price: None,
                volume: 1_000.0,
                close_time: None,
                captured_at: Utc.with_ymd_and_hms(2026, 12, 12, 0, 0, 0).unwrap(),
                provider: "TEST".to_string(),
            },
            PredictionSnapshot {
                market_id: "above-105k".to_string(),
                slug: "above-105k".to_string(),
                symbol: "BTC-USD".to_string(),
                probability: 0.30,
                strike: Some(Decimal::try_from(105_000.0).unwrap()),
                oracle_price: None,
                volume: 800.0,
                close_time: None,
                captured_at: Utc.with_ymd_and_hms(2026, 12, 12, 0, 0, 0).unwrap(),
                provider: "TEST".to_string(),
            },
        ];
        let bands = build_likelihood_bands(&snapshots, 100_000.0, 0.05, 6);
        // Stripes tile the whole ±5% range, not just the strike columns.
        assert!(
            bands.len() >= 4,
            "expected stripes across the range, got {}",
            bands.len()
        );
        let total: f64 = bands.iter().map(|band| band.probability).sum();
        assert!(
            (total - 0.55).abs() < 1e-6,
            "stripe mass should be S(lo)-S(hi), got {total}"
        );
        // The band containing the 95k strike counts its samples.
        assert!(bands.iter().any(|band| band.samples >= 1));
    }

    #[test]
    fn range_distribution_percentiles_bracket_the_strikes() {
        let snapshots = vec![
            snapshot("a", "ETH-USD", 0.95, Some(3_000.0)),
            snapshot("b", "ETH-USD", 0.75, Some(3_200.0)),
            snapshot("c", "ETH-USD", 0.50, Some(3_400.0)),
            snapshot("d", "ETH-USD", 0.20, Some(3_600.0)),
        ];
        let distributions = build_range_distributions(&snapshots, 10);
        let distribution = distributions.first().unwrap();
        let p = distribution.percentiles;
        assert!(p.p10 < p.q1);
        assert!(p.q1 < p.q3);
        assert!(p.q3 < p.p90);
        assert!(p.p10 >= (1.0 - SUPPORT_PAD).mul_add(3_000.0, -1.0));
        assert!(p.p90 <= (1.0 + SUPPORT_PAD).mul_add(3_600.0, 1.0));
    }

    #[test]
    fn range_distribution_groups_by_symbol() {
        let snapshots = vec![
            snapshot("btc-a", "BTC-USD", 0.8, Some(95_000.0)),
            snapshot("eth-a", "ETH-USD", 0.6, Some(3_000.0)),
            snapshot("btc-b", "BTC-USD", 0.4, Some(105_000.0)),
        ];
        let distributions = build_range_distributions(&snapshots, 4);
        assert_eq!(distributions.len(), 2);
        assert_eq!(distributions[0].symbol, "BTC-USD");
        assert_eq!(distributions[1].symbol, "ETH-USD");
    }

    #[test]
    fn snapshots_without_strikes_are_skipped() {
        let snapshots = vec![snapshot("m1", "BTC-USD", 0.5, None)];
        assert_eq!(build_range_distributions(&snapshots, 4).len(), 0);
        assert_eq!(build_likelihood_bands(&snapshots, 100.0, 0.05, 4).len(), 0);
    }

    #[test]
    fn survival_function_is_monotone_and_bounded() {
        let snapshots = vec![
            snapshot("a", "BTC-USD", 0.9, Some(99_000.0)),
            // Non-monotone input on purpose: higher strike with higher prob.
            snapshot("b", "BTC-USD", 0.95, Some(101_000.0)),
        ];
        let (strikes, probs) = survival_samples(&snapshots);
        assert_eq!(strikes, vec![99_000.0, 101_000.0]);
        assert!(probs[0] >= probs[1]);

        let mut previous = f64::MAX;
        for price in (90_000..=110_000).step_by(250) {
            let value = survival_at(&strikes, &probs, f64::from(price));
            assert!((0.0..=1.0).contains(&value));
            assert!(
                value <= previous,
                "survival must not rise with price at {price}"
            );
            previous = value;
        }
    }

    #[test]
    fn clamped_probability_stays_in_range() {
        let mut market = PredictionMarket {
            id: "m".to_string(),
            slug: "s".to_string(),
            question: "q".to_string(),
            description: None,
            outcome: None,
            probability: 1.7,
            strike: None,
            volume: 0.0,
            liquidity: 0.0,
            created_time: Utc.with_ymd_and_hms(2026, 1, 1, 0, 0, 0).unwrap(),
            close_time: None,
            is_resolved: false,
            oracle_price: None,
            oracle_currency: None,
            url: String::new(),
            provider: "TEST".to_string(),
        };
        assert!((market.clamped_probability() - 1.0).abs() < f64::EPSILON);
        market.probability = -0.3;
        assert!(market.clamped_probability().abs() < f64::EPSILON);
    }
}
