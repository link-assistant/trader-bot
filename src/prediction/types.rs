//! Prediction-market related types.
//!
//! These types model markets where traders bet on the outcome of future
//! events (elections, price levels, sports, ...). The probabilities quoted by
//! such markets are used by the monitoring web view to draw likelihood
//! stripes over the price chart (see issue #14).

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
    /// Oracle price at capture time, if the market exposes one.
    pub oracle_price: Option<Money>,
    /// Trading volume in USD at capture time.
    pub volume: f64,
    /// When the snapshot was captured.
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

/// Builds likelihood bands from prediction snapshots around a center price.
///
/// Each snapshot contributes its oracle price (if any) to a band; bands are
/// computed by splitting the `band_count` equal-width ranges between
/// `center * (1 - spread)` and `center * (1 + spread)`. The probability of a
/// band is the average probability of the snapshots that fall into it.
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

    let width = (hi - lo) / f64::from(band_count as u32);
    let mut sums = vec![0.0_f64; band_count];
    let mut counts = vec![0_u32; band_count];

    for snapshot in snapshots {
        let price = snapshot
            .oracle_price
            .as_ref()
            .map_or(0.0, |m| m.amount().to_f64().unwrap_or(0.0));
        if price < lo || price > hi {
            continue;
        }
        let floored = ((price - lo) / width).floor();
        let offset = usize::try_from(floored as i64).unwrap_or(0);
        let index = offset.min(band_count - 1);
        sums[index] += snapshot.probability;
        counts[index] += 1;
    }

    sums.into_iter()
        .zip(&counts)
        .enumerate()
        .filter(|(_, (_, count))| **count > 0)
        .map(|(index, (sum, count))| LikelihoodBand {
            low: width.mul_add(f64::from(index as u32), lo),
            high: width.mul_add(f64::from((index + 1) as u32), lo),
            probability: (sum / f64::from(*count)).clamp(0.0, 1.0),
            samples: *count,
        })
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
            oracle_price: price.map(|p| Money::new(Decimal::try_from(p).unwrap(), "USD")),
            volume: 1000.0,
            captured_at: Utc.with_ymd_and_hms(2026, 12, 12, 0, 0, 0).unwrap(),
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
            assert!(band.samples >= 1);
        }
    }

    #[test]
    fn bands_are_empty_for_degenerate_inputs() {
        let snapshots = vec![snapshot("m1", "BTC-USD", 0.5, Some(100.0))];
        assert_eq!(build_likelihood_bands(&snapshots, 0.0, 0.05, 4).len(), 0);
        assert_eq!(build_likelihood_bands(&snapshots, 100.0, 0.0, 4).len(), 0);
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
