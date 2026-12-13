//! Prediction-market provider abstraction.
//!
//! Mirrors [`crate::exchange::ExchangeProvider`]: an async trait that lets
//! the monitoring layer pull likelihood data from different prediction-market
//! platforms (Manifold, and in the future others) through a unified interface.

use std::collections::HashMap;

use async_trait::async_trait;
use thiserror::Error;

use super::{PredictionMarket, PredictionMarketInfo, PredictionSnapshot, VenuePricePoint};

/// Errors returned by prediction-market providers.
#[derive(Debug, Error)]
pub enum PredictionError {
    /// The underlying HTTP request failed.
    #[error("HTTP request failed: {0}")]
    Http(#[from] reqwest::Error),
    /// The provider response could not be parsed.
    #[error("failed to parse provider response: {0}")]
    Json(#[from] serde_json::Error),
    /// The requested market does not exist.
    #[error("market not found: {0}")]
    MarketNotFound(String),
    /// The provider returned an error payload.
    #[error("provider error: {0}")]
    Provider(String),
}

/// Convenience result type for prediction-market operations.
pub type PredictionResult<T> = Result<T, PredictionError>;

/// Trait for prediction-market API providers.
///
/// Implementations translate provider-specific payloads into the common
/// [`PredictionMarket`] / [`PredictionSnapshot`] types used by the monitoring
/// web view.
#[async_trait]
pub trait PredictionMarketProvider: Send + Sync {
    /// Returns information about this provider.
    fn info(&self) -> &PredictionMarketInfo;

    /// Returns the provider identifier.
    fn id(&self) -> &str {
        &self.info().id
    }

    /// Returns the provider name.
    fn name(&self) -> &str {
        &self.info().name
    }

    /// Tests the connection to the provider.
    async fn ping(&self) -> PredictionResult<()>;

    /// Advances the provider's internal state by one step.
    ///
    /// The simulated provider jitters probabilities so the monitoring view
    /// shows moving likelihoods between refreshes; live providers keep the
    /// default no-op.
    async fn advance(&self) -> PredictionResult<()> {
        Ok(())
    }

    /// Looks up a single market by its slug.
    async fn get_market(&self, slug: &str) -> PredictionResult<PredictionMarket>;

    /// Discovers all markets at this venue that track the given slug.
    ///
    /// Single-market venues keep the default (the one market with that
    /// slug); venues that list several related markets for one tracked
    /// symbol override this. The aggregated provider fans this out across
    /// all its venues so one slug can collect markets from ≥2 venues
    /// (REQ-005).
    async fn discover_markets(&self, slug: &str) -> PredictionResult<Vec<PredictionMarket>> {
        Ok(vec![self.get_market(slug).await?])
    }

    /// Identifiers of the prediction venues behind this provider.
    ///
    /// Single-venue providers return their own id; the aggregated provider
    /// returns the ids of all venues it aggregates (REQ-018).
    fn venue_ids(&self) -> Vec<String> {
        vec![self.id().to_string()]
    }

    /// Searches markets by a free-text term.
    async fn search_markets(
        &self,
        term: &str,
        limit: u32,
    ) -> PredictionResult<Vec<PredictionMarket>>;

    /// Fetches current probabilities for a batch of market ids.
    async fn get_probabilities(
        &self,
        market_ids: &[String],
    ) -> PredictionResult<HashMap<String, f64>>;

    /// Fetches the venue-provided time+price history for one market (REQ-013).
    ///
    /// Venues that expose a price time series (Polymarket's CLOB price
    /// history, Manifold's oracle feed) return their own buckets; venues
    /// without one keep the default empty response so the monitoring layer
    /// simply has no venue history to overlay.
    async fn market_history(&self, slug: &str) -> PredictionResult<Vec<VenuePricePoint>> {
        let _ = slug;
        Ok(Vec::new())
    }

    /// Builds a snapshot of a market for chart storage.
    ///
    /// The default implementation fetches the market and converts it; providers
    /// may override it with a cheaper batched call.
    async fn snapshot(&self, slug: &str, symbol: &str) -> PredictionResult<PredictionSnapshot> {
        let market = self.get_market(slug).await?;
        let probability = market.clamped_probability();
        let oracle_price = market.oracle_price.map(|price| {
            crate::domain::Money::new(price, market.oracle_currency.as_deref().unwrap_or("USD"))
        });
        Ok(PredictionSnapshot {
            market_id: market.id,
            slug: market.slug,
            symbol: symbol.to_string(),
            probability,
            strike: market.strike,
            oracle_price,
            volume: market.volume,
            close_time: market.close_time,
            captured_at: chrono::Utc::now(),
            provider: self.id().to_string(),
        })
    }
}
