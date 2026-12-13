//! Aggregated multi-venue prediction-market provider (REQ-005).
//!
//! Holds several [`PredictionMarketProvider`]s (e.g. Manifold + Polymarket)
//! behind the same trait so the monitoring layer pulls likelihoods from
//! **one or more venues, not a single source**:
//!
//! - [`Self::discover_markets`] fans one tracked slug out to every venue and
//!   collects the markets each venue lists for it. Collected market ids are
//!   venue-prefixed (`"{venue_id}:{market_id}"`) so batched probability
//!   lookups route back to the right venue.
//! - [`Self::get_probabilities`] splits the prefixes, groups ids per venue,
//!   calls each venue once per batch, and merges the results.
//! - [`Self::market_history`] concatenates every venue's own time+price
//!   series (each point carries its venue for provenance, REQ-013).
//!
//! A venue that fails is skipped (logged) instead of aborting the whole
//! refresh; the aggregate only errors when *no* venue could serve the
//! request.

use std::collections::HashMap;
use std::sync::Arc;

use async_trait::async_trait;
use tracing::warn;

use super::{
    PredictionError, PredictionMarket, PredictionMarketInfo, PredictionMarketProvider,
    PredictionResult, PredictionSnapshot, VenuePricePoint,
};

/// Builds a venue-prefixed market id (`"POLYMARKET:7770268"`).
#[must_use]
pub fn prefixed_id(provider: &str, market_id: &str) -> String {
    format!("{provider}:{market_id}")
}

/// Splits a venue-prefixed market id into `(venue, market_id)`.
///
/// Ids without a prefix return `(None, id)` — callers then broadcast the id
/// to every venue.
#[must_use]
pub fn split_prefixed_id(id: &str) -> (Option<&str>, &str) {
    match id.split_once(':') {
        Some((venue, rest)) if !venue.is_empty() && !rest.is_empty() => (Some(venue), rest),
        _ => (None, id),
    }
}

/// Aggregates several prediction venues behind one provider interface.
#[derive(Clone)]
pub struct AggregatedPredictionProvider {
    info: PredictionMarketInfo,
    venues: Vec<Arc<dyn PredictionMarketProvider>>,
}

impl AggregatedPredictionProvider {
    /// Creates an aggregator over the given venues.
    #[must_use]
    pub fn new(venues: Vec<Arc<dyn PredictionMarketProvider>>) -> Self {
        Self {
            info: PredictionMarketInfo::new(
                "AGGREGATED",
                "Aggregated prediction venues",
                "multi-venue",
            ),
            venues,
        }
    }

    /// Returns the aggregated venues.
    #[must_use]
    pub fn venues(&self) -> &[Arc<dyn PredictionMarketProvider>] {
        &self.venues
    }

    /// Finds the venue with the given identifier, if present.
    fn venue(&self, id: &str) -> Option<Arc<dyn PredictionMarketProvider>> {
        self.venues.iter().find(|venue| venue.id() == id).cloned()
    }
}

#[async_trait]
impl PredictionMarketProvider for AggregatedPredictionProvider {
    fn info(&self) -> &PredictionMarketInfo {
        &self.info
    }

    fn venue_ids(&self) -> Vec<String> {
        self.venues
            .iter()
            .map(|venue| venue.id().to_string())
            .collect()
    }

    async fn ping(&self) -> PredictionResult<()> {
        let mut last_error = None;
        let mut any_up = false;
        for venue in &self.venues {
            match venue.ping().await {
                Ok(()) => any_up = true,
                Err(e) => {
                    warn!("venue {} ping failed: {e}", venue.id());
                    last_error = Some(e);
                }
            }
        }
        if any_up {
            return Ok(());
        }
        Err(last_error
            .unwrap_or_else(|| PredictionError::Provider("no venues configured".to_string())))
    }

    async fn advance(&self) -> PredictionResult<()> {
        for venue in &self.venues {
            if let Err(e) = venue.advance().await {
                warn!("failed to advance venue {}: {e}", venue.id());
            }
        }
        Ok(())
    }

    async fn get_market(&self, slug: &str) -> PredictionResult<PredictionMarket> {
        let mut last_error = None;
        for venue in &self.venues {
            match venue.get_market(slug).await {
                Ok(market) => return Ok(market),
                Err(e) => {
                    warn!("venue {} has no market {slug}: {e}", venue.id());
                    last_error = Some(e);
                }
            }
        }
        Err(last_error.unwrap_or_else(|| PredictionError::MarketNotFound(slug.to_string())))
    }

    async fn discover_markets(&self, slug: &str) -> PredictionResult<Vec<PredictionMarket>> {
        let mut markets = Vec::new();
        for venue in &self.venues {
            match venue.discover_markets(slug).await {
                Ok(mut found) => {
                    // Venue-prefix the ids so batched probability lookups
                    // route back to the originating venue.
                    for market in &mut found {
                        market.id = prefixed_id(&market.provider, &market.id);
                    }
                    markets.append(&mut found);
                }
                Err(e) => warn!("venue {} discovery failed for {slug}: {e}", venue.id()),
            }
        }
        if markets.is_empty() {
            return Err(PredictionError::MarketNotFound(slug.to_string()));
        }
        Ok(markets)
    }

    async fn search_markets(
        &self,
        term: &str,
        limit: u32,
    ) -> PredictionResult<Vec<PredictionMarket>> {
        let mut markets = Vec::new();
        for venue in &self.venues {
            match venue.search_markets(term, limit).await {
                Ok(mut found) => {
                    for market in &mut found {
                        market.id = prefixed_id(&market.provider, &market.id);
                    }
                    markets.append(&mut found);
                }
                Err(e) => warn!("venue {} search failed: {e}", venue.id()),
            }
        }
        markets.truncate(limit as usize);
        Ok(markets)
    }

    async fn get_probabilities(
        &self,
        market_ids: &[String],
    ) -> PredictionResult<HashMap<String, f64>> {
        // Group ids by their venue prefix; unprefixed ids are broadcast to
        // every venue (first result wins).
        let mut grouped: HashMap<Option<String>, Vec<String>> = HashMap::new();
        for id in market_ids {
            let (venue, rest) = split_prefixed_id(id);
            grouped
                .entry(venue.map(str::to_string))
                .or_default()
                .push(rest.to_string());
        }

        let mut result = HashMap::new();
        let mut last_error = None;
        for (venue_id, ids) in grouped {
            let targets: Vec<Arc<dyn PredictionMarketProvider>> = venue_id.as_deref().map_or_else(
                || self.venues.clone(),
                |id| {
                    let venue = self.venue(id);
                    if venue.is_none() {
                        warn!("no aggregated venue with id {id}");
                    }
                    venue.into_iter().collect()
                },
            );
            for venue in targets {
                match venue.get_probabilities(&ids).await {
                    Ok(probs) => {
                        for (id, probability) in probs {
                            let key = venue_id.as_deref().map_or_else(
                                || prefixed_id(venue.id(), &id),
                                |prefix| prefixed_id(prefix, &id),
                            );
                            result.entry(key).or_insert(probability);
                        }
                    }
                    Err(e) => {
                        warn!("venue {} probabilities failed: {e}", venue.id());
                        last_error = Some(e);
                    }
                }
            }
        }

        if result.is_empty() {
            if let Some(e) = last_error {
                return Err(e);
            }
        }
        Ok(result)
    }

    async fn market_history(&self, slug: &str) -> PredictionResult<Vec<VenuePricePoint>> {
        let mut points = Vec::new();
        let mut last_error = None;
        let mut served = false;
        for venue in &self.venues {
            match venue.market_history(slug).await {
                Ok(mut found) => {
                    points.append(&mut found);
                    served = true;
                }
                Err(e) => {
                    warn!("venue {} history failed for {slug}: {e}", venue.id());
                    last_error = Some(e);
                }
            }
        }
        if !served {
            if let Some(e) = last_error {
                return Err(e);
            }
        }
        Ok(points)
    }

    async fn snapshot(&self, slug: &str, symbol: &str) -> PredictionResult<PredictionSnapshot> {
        // Delegate to the first venue that knows the slug so the snapshot
        // carries that venue's provenance, not the aggregator's.
        let mut last_error = None;
        for venue in &self.venues {
            match venue.snapshot(slug, symbol).await {
                Ok(snapshot) => return Ok(snapshot),
                Err(e) => last_error = Some(e),
            }
        }
        Err(last_error.unwrap_or_else(|| PredictionError::MarketNotFound(slug.to_string())))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::prediction::{PredictionMarketInfo, SimulatedPredictionProvider};

    fn simulated(id: &str) -> Arc<SimulatedPredictionProvider> {
        Arc::new(SimulatedPredictionProvider::with_info(
            PredictionMarketInfo::new(id, format!("{id} venue"), "https://example.test"),
        ))
    }

    #[test]
    fn prefixed_ids_round_trip() {
        assert_eq!(prefixed_id("POLYMARKET", "7770268"), "POLYMARKET:7770268");
        assert_eq!(
            split_prefixed_id("POLYMARKET:7770268"),
            (Some("POLYMARKET"), "7770268")
        );
        assert_eq!(split_prefixed_id("abc123"), (None, "abc123"));
        // Degenerate prefixes stay unprefixed.
        assert_eq!(split_prefixed_id(":abc"), (None, ":abc"));
        assert_eq!(split_prefixed_id("POLY:"), (None, "POLY:"));
    }

    #[tokio::test]
    async fn venue_ids_lists_every_venue() {
        let aggregator =
            AggregatedPredictionProvider::new(vec![simulated("MANIFOLD"), simulated("POLYMARKET")]);
        assert_eq!(aggregator.venue_ids(), vec!["MANIFOLD", "POLYMARKET"]);
    }

    #[tokio::test]
    async fn discover_markets_fans_out_and_prefixes_ids() {
        let first = simulated("VENUE-A");
        first
            .add_market("btc-a", "Will BTC be above $50,000?", 0.6, None, 100.0)
            .await;
        let second = simulated("VENUE-B");
        second
            .add_market("btc-b", "Will BTC be above $50,000?", 0.55, None, 200.0)
            .await;

        let aggregator = AggregatedPredictionProvider::new(vec![first, second]);
        let markets = aggregator.discover_markets("btc-a").await.unwrap();
        // VENUE-A knows the slug; VENUE-B does not and is skipped. The
        // simulated provider ids markets as "sim-{slug}".
        assert_eq!(markets.len(), 1);
        assert_eq!(markets[0].id, "VENUE-A:sim-btc-a");
        assert_eq!(markets[0].provider, "VENUE-A");
    }

    #[tokio::test]
    async fn discover_markets_collects_from_multiple_venues() {
        // Both venues list the same slug: the aggregate must return one
        // market per venue (REQ-005: ≥2 venues, not a single source).
        let first = simulated("VENUE-A");
        first
            .add_market("shared", "Will BTC be above $50,000?", 0.6, None, 100.0)
            .await;
        let second = simulated("VENUE-B");
        second
            .add_market("shared", "Will BTC be above $50,000?", 0.55, None, 200.0)
            .await;

        let aggregator = AggregatedPredictionProvider::new(vec![first, second]);
        let markets = aggregator.discover_markets("shared").await.unwrap();
        assert_eq!(markets.len(), 2);
        let ids: Vec<&str> = markets.iter().map(|m| m.id.as_str()).collect();
        assert!(ids.contains(&"VENUE-A:sim-shared"));
        assert!(ids.contains(&"VENUE-B:sim-shared"));
    }

    #[tokio::test]
    async fn discover_markets_errors_when_no_venue_knows_the_slug() {
        let aggregator = AggregatedPredictionProvider::new(vec![simulated("VENUE-A")]);
        let error = aggregator.discover_markets("missing").await.unwrap_err();
        assert!(matches!(error, PredictionError::MarketNotFound(_)));
    }

    #[tokio::test]
    async fn probabilities_route_back_to_the_right_venue() {
        let first = simulated("VENUE-A");
        first
            .add_market("btc-a", "Will BTC be above $50,000?", 0.6, None, 100.0)
            .await;
        let second = simulated("VENUE-B");
        second
            .add_market("eth-b", "Will ETH be above $3,000?", 0.4, None, 200.0)
            .await;

        let aggregator = AggregatedPredictionProvider::new(vec![first, second]);
        let ids = vec!["VENUE-A:btc-a".to_string(), "VENUE-B:eth-b".to_string()];
        let probs = aggregator.get_probabilities(&ids).await.unwrap();
        assert!((probs["VENUE-A:btc-a"] - 0.6).abs() < f64::EPSILON);
        assert!((probs["VENUE-B:eth-b"] - 0.4).abs() < f64::EPSILON);
    }

    #[tokio::test]
    async fn unprefixed_ids_are_broadcast_to_every_venue() {
        let first = simulated("VENUE-A");
        first
            .add_market("shared", "Will BTC be above $50,000?", 0.6, None, 100.0)
            .await;
        let second = simulated("VENUE-B");
        second
            .add_market("shared", "Will BTC be above $50,000?", 0.55, None, 200.0)
            .await;

        let aggregator = AggregatedPredictionProvider::new(vec![first, second]);
        let probs = aggregator
            .get_probabilities(&["shared".to_string()])
            .await
            .unwrap();
        // Both venues answer; the result keeps both provenance keys.
        assert!(probs.contains_key("VENUE-A:shared"));
        assert!(probs.contains_key("VENUE-B:shared"));
    }

    #[tokio::test]
    async fn market_history_concatenates_venues() {
        let first = simulated("VENUE-A");
        first
            .add_market("btc-a", "Will BTC be above $50,000?", 0.6, None, 100.0)
            .await;
        let second = simulated("VENUE-B");
        second
            .add_market("btc-b", "Will BTC be above $50,000?", 0.55, None, 200.0)
            .await;

        let aggregator = AggregatedPredictionProvider::new(vec![first, second]);
        // Simulated venues expose no history; the aggregate stays empty
        // without erroring (a venue without history is not a failure).
        let points = aggregator.market_history("btc-a").await.unwrap();
        assert_eq!(points.len(), 0);
    }

    #[tokio::test]
    async fn snapshot_carries_the_serving_venue_provenance() {
        let venue = simulated("VENUE-A");
        venue
            .add_market("btc-a", "Will BTC be above $50,000?", 0.6, None, 100.0)
            .await;
        let aggregator = AggregatedPredictionProvider::new(vec![venue]);
        let snapshot = aggregator.snapshot("btc-a", "BTC-USD").await.unwrap();
        assert_eq!(snapshot.provider, "VENUE-A");
    }
}
