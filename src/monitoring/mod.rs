//! Monitoring web view for prices vs prediction markets (issue #14).
//!
//! This module serves the web view described in the issue: a TradingView
//! (Lightweight Charts) graph with exchange prices overlaid with prediction
//! market likelihoods as blue horizontal stripes, dashed trend continuations,
//! min/max price-at-time overlays, and a panel showing how the bot trades
//! (planned orders).
//!
//! - [`MonitoringState`] — shared state (prices, prediction history, bands, orders)
//! - [`MonitoringRunner`] — periodic refresh loop pulling from providers
//! - [`TtlCache`] — in-memory TTL cache with stale-on-error fallback
//! - [`router`] / [`serve`] — the axum HTTP server with the embedded frontend
//! - [`write_demo_overview`] — deterministic demo payload for the GitHub Pages demo

mod cache;
mod demo;
mod runner;
mod server;
mod state;

pub use cache::{CacheEntry, TtlCache, DEFAULT_CACHE_TTL_SECS};
pub use demo::{export_reference_time, write_demo_overview, DemoExportError};
pub use runner::{MonitoringRunner, BAND_COUNT, BAND_SPREAD, DEFAULT_REFRESH_INTERVAL};
pub use server::{router, serve};
pub use state::{BandHistoryEntry, MonitoringState, PricePoint};
