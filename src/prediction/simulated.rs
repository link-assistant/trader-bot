//! Simulated prediction-market provider for demos and tests.
//!
//! Holds in-memory markets whose probability and oracle price can be updated
//! at runtime, so the monitoring web view can be exercised without network
//! access (used by `--monitor` with simulated data and by unit tests).

use std::collections::HashMap;
use std::sync::Arc;

use async_trait::async_trait;
use rust_decimal::Decimal;
use tokio::sync::RwLock;

use super::{
    PredictionError, PredictionMarket, PredictionMarketInfo, PredictionMarketProvider,
    PredictionResult,
};

/// One simulated market.
#[derive(Debug, Clone)]
struct SimulatedMarket {
    question: String,
    probability: f64,
    oracle_price: Option<Decimal>,
    volume: f64,
}

/// In-memory prediction provider with mutable state.
#[derive(Debug)]
pub struct SimulatedPredictionProvider {
    info: PredictionMarketInfo,
    markets: Arc<RwLock<HashMap<String, SimulatedMarket>>>,
}

impl SimulatedPredictionProvider {
    /// Creates an empty simulated provider.
    #[must_use]
    pub fn new() -> Self {
        Self {
            info: PredictionMarketInfo::new(
                "SIMULATED",
                "Simulated Prediction Markets",
                "https://localhost/",
            ),
            markets: Arc::new(RwLock::new(HashMap::new())),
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
        let slug = slug.into();
        let market = SimulatedMarket {
            question: question.into(),
            probability: probability.clamp(0.0, 1.0),
            oracle_price,
            volume,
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
            volume: market.volume,
            liquidity: 0.0,
            created_time: chrono::Utc::now(),
            close_time: None,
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
}
