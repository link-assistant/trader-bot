//! Prediction-market data layer.
//!
//! This module provides the abstraction used by the monitoring web view to
//! overlay prediction-market likelihoods on top of exchange price charts
//! (issue #14). It mirrors the [`crate::exchange`] provider pattern:
//!
//! - [`PredictionMarketProvider`] — async trait for prediction-market APIs
//! - [`ManifoldProvider`] — concrete provider for the Manifold markets API
//! - [`PolymarketProvider`] — concrete provider for Polymarket (Gamma + Data
//!   API)
//! - [`AggregatedPredictionProvider`] — fans one slug out to several venues
//!   so likelihoods come from one or more venues, not a single source
//! - [`SimulatedPredictionProvider`] — in-memory provider for demos and tests
//! - [`BinancePriceProvider`] — live public price feed (R5)
//! - [`PredictionSnapshot`] / [`LikelihoodBand`] / [`RangeDistribution`] —
//!   chart-facing data shapes

mod aggregate;
mod binance;
mod manifold;
mod polymarket;
mod provider;
mod simulated;
mod types;

pub use aggregate::{prefixed_id, split_prefixed_id, AggregatedPredictionProvider};
pub use binance::{binance_symbol, BinancePriceProvider, LiveTicker};
pub use manifold::{ManifoldProvider, DEFAULT_BASE_URL as MANIFOLD_DEFAULT_BASE_URL};
pub use polymarket::{
    PolymarketProvider, DEFAULT_DATA_BASE_URL as POLYMARKET_DEFAULT_DATA_BASE_URL,
    DEFAULT_GAMMA_BASE_URL as POLYMARKET_DEFAULT_GAMMA_BASE_URL,
};
pub use provider::{PredictionError, PredictionMarketProvider, PredictionResult};
pub use simulated::{normal_survival, seed_strike_ladder, SimulatedPredictionProvider};
pub use types::{
    build_likelihood_bands, build_range_distributions, LikelihoodBand, PredictionMarket,
    PredictionMarketInfo, PredictionSnapshot, PricePercentiles, RangeBucket, RangeDistribution,
    VenuePricePoint,
};
