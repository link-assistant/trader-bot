//! Prediction-market data layer.
//!
//! This module provides the abstraction used by the monitoring web view to
//! overlay prediction-market likelihoods on top of exchange price charts
//! (issue #14). It mirrors the [`crate::exchange`] provider pattern:
//!
//! - [`PredictionMarketProvider`] — async trait for prediction-market APIs
//! - [`ManifoldProvider`] — concrete provider for the Manifold markets API
//! - [`SimulatedPredictionProvider`] — in-memory provider for demos and tests
//! - [`PredictionSnapshot`] / [`LikelihoodBand`] — chart-facing data shapes

mod manifold;
mod provider;
mod simulated;
mod types;

pub use manifold::{ManifoldProvider, DEFAULT_BASE_URL};
pub use provider::{PredictionError, PredictionMarketProvider, PredictionResult};
pub use simulated::SimulatedPredictionProvider;
pub use types::{
    build_likelihood_bands, LikelihoodBand, PredictionMarket, PredictionMarketInfo,
    PredictionSnapshot,
};
