//! In-memory TTL cache with stale-on-error fallback for collected feed data.
//!
//! The monitoring server collects exchange and prediction-market data on a
//! fixed refresh interval. The cache serves two purposes:
//!
//! - **Deduplication** — a refresh inside the TTL window reuses the fresh
//!   entry instead of re-hitting the venue (protects short intervals and
//!   bursty configurations from hammering public APIs).
//! - **Stale fallback** — when a venue is briefly unreachable, the last good
//!   payload stays available so the view keeps showing real collected data
//!   instead of gaps.
//!
//! # Associative-stack note
//!
//! The associative tech stack's native store (`link-cli` over `doublets-rs`)
//! requires Rust 1.89+, above this crate's MSRV (1.85), so the native cache
//! is a plain in-memory map. The browser side keeps its durable cache in
//! IndexedDB (`web/cache.js`), matching the stack's browser storage guidance
//! (the `doublets-web` compatibility target). Configuration flows through
//! `lino-arguments` (the stack's configuration boundary) via the
//! `TRADER_BOT_MONITOR_CACHE_TTL` environment variable.

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::Duration;

use chrono::{DateTime, Utc};

/// Default cache TTL for collected live feed data (seconds).
///
/// Overridable with `--monitor-cache-ttl` / `TRADER_BOT_MONITOR_CACHE_TTL`;
/// `0` disables the cache.
pub const DEFAULT_CACHE_TTL_SECS: u64 = 10;

/// A cached value with the time it was stored.
#[derive(Debug, Clone)]
pub struct CacheEntry<V> {
    /// The cached value.
    pub value: V,
    /// When the value was stored (UTC).
    pub stored_at: DateTime<Utc>,
}

/// A small thread-safe TTL map keyed by string.
///
/// Entries older than the TTL are still returned by [`TtlCache::stale`] for
/// the stale-on-error fallback; [`TtlCache::fresh`] only returns entries
/// within the TTL.
#[derive(Debug)]
pub struct TtlCache<V> {
    ttl: Duration,
    entries: Mutex<HashMap<String, CacheEntry<V>>>,
}

impl<V: Clone> TtlCache<V> {
    /// Creates an empty cache; entries older than `ttl` are stale.
    #[must_use]
    pub fn new(ttl: Duration) -> Self {
        Self {
            ttl,
            entries: Mutex::new(HashMap::new()),
        }
    }

    /// Returns the configured TTL.
    #[must_use]
    pub const fn ttl(&self) -> Duration {
        self.ttl
    }

    /// Returns the value for `key` when it was stored strictly within the
    /// TTL (a zero TTL therefore never serves as fresh).
    pub fn fresh(&self, key: &str, now: DateTime<Utc>) -> Option<V> {
        let entries = self.entries.lock().unwrap_or_else(|e| e.into_inner());
        let entry = entries.get(key)?;
        let age = now.signed_duration_since(entry.stored_at);
        let ttl = chrono::Duration::from_std(self.ttl).unwrap_or_default();
        if age < ttl {
            Some(entry.value.clone())
        } else {
            None
        }
    }

    /// Returns the entry for `key` however old it is (stale fallback).
    pub fn stale(&self, key: &str) -> Option<CacheEntry<V>> {
        let entries = self.entries.lock().unwrap_or_else(|e| e.into_inner());
        entries.get(key).cloned()
    }

    /// Stores `value` under `key`, replacing any previous entry.
    pub fn insert(&self, key: &str, value: V, now: DateTime<Utc>) {
        let mut entries = self.entries.lock().unwrap_or_else(|e| e.into_inner());
        entries.insert(
            key.to_string(),
            CacheEntry {
                value,
                stored_at: now,
            },
        );
    }

    /// Number of cached entries.
    pub fn len(&self) -> usize {
        let entries = self.entries.lock().unwrap_or_else(|e| e.into_inner());
        entries.len()
    }

    /// Whether the cache holds no entries.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fresh_entry_is_returned_within_ttl() {
        let cache = TtlCache::new(Duration::from_secs(10));
        let stored = Utc::now();
        cache.insert("btc", vec![1, 2, 3], stored);

        let fresh = cache.fresh("btc", stored + chrono::Duration::seconds(5));
        assert_eq!(fresh, Some(vec![1, 2, 3]));
    }

    #[test]
    fn expired_entry_is_not_fresh_but_still_stale() {
        let cache = TtlCache::new(Duration::from_secs(10));
        let stored = Utc::now();
        cache.insert("btc", 42, stored);

        let later = stored + chrono::Duration::seconds(11);
        assert_eq!(cache.fresh("btc", later), None);
        let stale = cache.stale("btc").expect("stale entry present");
        assert_eq!(stale.value, 42);
        assert_eq!(stale.stored_at, stored);
    }

    #[test]
    fn missing_keys_return_none() {
        let cache: TtlCache<i32> = TtlCache::new(Duration::from_secs(10));
        assert_eq!(cache.fresh("nope", Utc::now()), None);
        assert!(cache.stale("nope").is_none());
        assert!(cache.is_empty());
    }

    #[test]
    fn insert_replaces_previous_entry() {
        let cache = TtlCache::new(Duration::from_secs(10));
        let now = Utc::now();
        cache.insert("k", "first", now);
        cache.insert("k", "second", now);
        assert_eq!(cache.len(), 1);
        assert_eq!(cache.fresh("k", now), Some("second"));
    }

    #[test]
    fn zero_ttl_marks_everything_stale_immediately() {
        let cache = TtlCache::new(Duration::ZERO);
        let now = Utc::now();
        cache.insert("k", 1, now);
        assert_eq!(cache.fresh("k", now), None);
        assert_eq!(cache.stale("k").map(|entry| entry.value), Some(1));
    }
}
