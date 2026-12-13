# 05 — Implementation Plan, Testing Strategy, CI/CD Impact, Risks

This document sequences the feature implementation (R1–R7) planned in
[04-solutions.md](04-solutions.md), defines the testing strategy, analyzes the
impact on the existing CI/CD pipeline, and lists risks.

## 0. Implementation status (updated in this PR)

This PR lands the first implementation slice alongside the case study:

| Planned step | Status | Where |
| --- | --- | --- |
| 1.1 `prediction` module (trait + types) | ✅ Done (`PredictionMarket`, `PredictionSnapshot`; the ±5% `LikelihoodBand` window was later replaced by the strike-survival `RangeDistribution`, see DEC-004) | `src/prediction/types.rs`, `src/prediction/provider.rs` |
| 1.2 `ManifoldProvider` | ✅ Done (perp markets derive a bullish proxy from long/short pools; `probability: null` handled) | `src/prediction/manifold.rs` |
| 1.6 `SimulatedPredictionProvider` | ✅ Done | `src/prediction/simulated.rs` |
| 1.7 Projection math | ✅ Done client-side (dashed continuation to most-likely band midpoint) | `web/app.js` |
| Phase 3 API service | ✅ Done (HTTP/JSON; WebSocket deferred to Phase 2) | `src/monitoring/server.rs` |
| Phase 4 frontend | ✅ Done (React 18 UMD + Lightweight Charts 5.4 + heatmap plugin, no build step) | `web/index.html`, `web/app.js`, `web/styles.css` |
| Bot monitoring panel | ✅ Done (planned orders + buy/sell totals from `BalancerEngine` dry run) | `src/monitoring/runner.rs`, `web/app.js` |
| `--monitor` CLI mode | ✅ Done (`--monitor-bind`, `--monitor-port`, `--monitor-interval`) | `src/cli.rs`, `src/main.rs` |
| GitHub Pages demo | ✅ Done (static `web/` deploy + deterministic demo payload + demo badge fallback) | `.github/workflows/pages.yml`, `src/monitoring/demo.rs`, `web/data/overview.json` |
| `--monitor-export` demo export | ✅ Done (writes `web/data/overview.json` through the same `OverviewResponse` shape as the live API) | `src/monitoring/demo.rs`, `src/cli.rs` |
| Phase 5 monitoring stack | ✅ Done (Prometheus scrape config, Alertmanager rules, Grafana dashboard JSON + README) | `docs/monitoring/` |
| 1.3/1.4 Polymarket/Kalshi providers | ✅ Polymarket done (`src/prediction/polymarket.rs`); Kalshi still planned | `src/prediction/polymarket.rs` |
| 1.5 `RangeAggregator` cross-venue merge | ✅ Done as `AggregatedPredictionProvider` (venue-prefixed ids, fan-out discovery, merged bands) | `src/prediction/aggregate.rs` |
| Phase 2 WebSocket streaming + Binance adapter | ✅ Done (browser WS feeds in `web/streams.js`; Binance REST live prices via `--monitor-live-prices`) | `web/streams.js`, `src/prediction/binance.rs` |

## 1. Phased roadmap

Each phase is independently reviewable and shippable; phases may be separate PRs
referencing issue #14 (the case-study deliverable itself lands in this PR).

### Phase 1 — Backend foundation (Rust crate)

| Step | Deliverable | Requirement |
| --- | --- | --- |
| 1.1 | `prediction` module: `PredictionMarketProvider` trait, `PriceRangeMarket`, `RangeBucket`, `RangeDistribution` types (serde) | R1 |
| 1.2 | `ManifoldProvider` (batch `market-probs` polling — cheapest venue, no auth) | R1, R5 |
| 1.3 | `PolymarketProvider` (Gamma discovery + Data API price history) | R1, R4, R5 |
| 1.4 | `KalshiProvider` (REST market data, no-auth) | R1, R5 |
| 1.5 | `RangeAggregator` (cross-venue weighted merge) | R1 |
| 1.6 | `SimulatedPredictionMarket` (offline fixture mirroring `SimulatedExchange`) | testability |
| 1.7 | Projection math `project_trend(...)` (pure function) | R3 |
| 1.8 | `history.rs` normalization → `RangePoint { time, min_price, max_price, p }` | R4 |

Rationale for order: Manifold first because a single batched HTTP call yields
usable data with zero auth and a generous rate limit (500 req/min), proving the
trait end-to-end before the heavier Polymarket/Kalshi integrations.

### Phase 2 — Real-time ingestion (Rust crate)

| Step | Deliverable | Requirement |
| --- | --- | --- |
| 2.1 | `prediction/stream.rs`: WS supervisor (reconnect w/ exponential backoff, heartbeat) | R5 |
| 2.2 | Complete `BinanceAdapter` market-data streaming TODO (`bookTicker`, `kline_1m`, combined streams) | R5 |
| 2.3 | Broadcast channel fan-out (`PriceTick`, `Candle`, `RangeUpdate`, `OrderEvent` envelope) | R5, R6 |
| 2.4 | Order-status event hooks in strategy/execution paths | R6 |

### Phase 3 — API service (Rust crate)

| Step | Deliverable | Requirement |
| --- | --- | --- |
| 3.1 | `server` module: axum app, REST snapshots (`/api/markets`, `/api/ranges`, `/api/orders`, `/api/plan`, `/api/wallet`) | R1, R4, R6 |
| 3.2 | `/ws/stream` WebSocket with per-client subscription filters | R5 |
| 3.3 | `/healthz`, `/readyz` (per-feed connectivity) | monitoring |
| 3.4 | `/metrics` (Prometheus export) + tracing JSON output | monitoring ("more monitoring systems") |
| 3.5 | CLI flag (e.g. `--serve`) to run the API alongside the bot; static file serving for the built web app | R7 |

Domain types (`Order`, `PlannedOrders`, `Wallet`, `Position`) already derive
`Serialize`/`Deserialize` — Phase 3.1 adds handlers, not new domain logic.

### Phase 4 — React web view (`web/` directory)

| Step | Deliverable | Requirement |
| --- | --- | --- |
| 4.1 | Vite + React + TypeScript scaffold; `lightweight-charts` v5.x + heatmap & series-markers plugins | R7 |
| 4.2 | `useLightweightChart` hook (chart lifecycle, resize, cleanup) | R7 |
| 4.3 | Data layer: REST snapshot + WS subscription hooks with reconnect | R5 |
| 4.4 | Blue horizontal stripes: heatmap series with blue ramp, α ∝ likelihood (default curve α ∈ [0.08, 0.85]) | R2 |
| 4.5 | Dashed/dotted projection line (+ optional fan) toward likely stripes, horizon = market close time | R3 |
| 4.6 | Min/max-at-time range bands (custom series or stepped area pair) | R4 |
| 4.7 | Bot panel: order markers (executed = solid, planned = hollow, tooltip = `reason`), orders/plan tables, wallet/positions | R6 |
| 4.8 | Settings panel: venue toggles, symbol picker, opacity curve tuning | R1, R2 |

### Phase 5 — Monitoring systems & docs

| Step | Deliverable | Requirement |
| --- | --- | --- |
| 5.1 | Grafana dashboard JSON + Prometheus scrape config under `docs/monitoring/` | "more monitoring systems" |
| 5.2 | Alertmanager rules (feed down, order rejection spike, WS reconnect storm) | "more monitoring systems" |
| 5.3 | User documentation (`docs/web-view.md`): runbook for local dev and deployment | R7 |

## 2. Testing strategy

- **Unit (Rust):** serde round-trips against captured API samples (fixtures under
  `tests/fixtures/`); `RangeAggregator` merge math; `project_trend` geometry
  (flat/skewed distributions); probability→alpha mapping boundaries (p=0, p=1,
  single bucket). Pure functions keep these deterministic.
- **Integration (Rust):** axum handlers via `tower::Service` tests against
  `SimulatedPredictionMarket` + `SimulatedExchange` — no network in CI.
- **Frontend:** keep chart logic in pure TS modules (bucket→cell mapping, alpha
  curve, projection endpoints) unit-tested with Vitest; the hook itself is thin.
  Optional Playwright smoke test in CI later (not in the first PRs to keep the
  pipeline unchanged).
- **Offline guarantee:** the simulator-backed path means the entire stack runs
  with no external APIs — usable in CI and for local development.

## 3. CI/CD impact analysis

Current pipeline (`.github/workflows/release.yml`): Detect Changes → Changelog
Fragment Check (skipped for docs-only changes) → Lint and Format → Test (3 OSes)
→ Build Package → Auto-release (main only).

| Change | Pipeline effect |
| --- | --- |
| This PR (docs + implementation) | Changelog fragment **required** in `changelog.d/` (code changes present); lint/test/build/browser-smoke must all stay green. |
| Rust implementation (Phases 1–3) | Changelog fragment **required** in `changelog.d/` (CONTRIBUTING.md); clippy pedantic+nursery with `-Dwarnings` applies; new files must stay under the 1000-line limit (`scripts/check-file-size.mjs` for `.rs`). |
| Web frontend (Phase 4, `web/`) | No build step (UMD React + htm + import-mapped ESM), so no npm build job. CI covers it with a module-aware syntax check (`node --input-type=module --check` per web module, plus `node --check` for the smoke script) in the lint job and a `browser-smoke` job (headless Chrome via puppeteer-core) that loads both the live server (in live-prices mode) and the static demo payload, asserting the chart canvas renders, no console errors occur, and the rendered price line (first and last points) is inside the chart's visible range. |
| Dependencies added (axum, reqwest, tower-http) | `cargo publish --dry-run --locked` in the Build job requires an updated `Cargo.lock` — committed with the change. |

Guardrails already in place that the plan respects: `unsafe_code = "forbid"`,
clippy warn-level pedantic/nursery lints, 1000-line file cap, changelog
fragment rule, cross-OS test matrix (no platform-specific code in Phases 1–3;
WS reconnect logic must be tested on Windows too).

## 4. Risks and mitigations

| Risk | Impact | Mitigation |
| --- | --- | --- |
| Prediction-market APIs change (Manifold API is explicitly alpha) | Broken ranges | Trait-based venue isolation; fixture-based tests catch schema drift early; venue toggles in UI let users disable a broken venue. |
| PredictIt unreachable/rate-limited | Missing venue | Treated as optional; verify reachability before implementing (research §6). |
| Rate limits (Manifold 500/min; Polymarket pagination/retention floors) | Throttling | Batch endpoints (market-probs up to 100 ids), polling intervals ≥1/min, local caching with `RwLock` snapshots. |
| Binance WS connection limits (24h cap, message limits) | Feed drops | Reconnect supervisor with backoff; combined-stream multiplexing to reduce connection count; `/readyz` surfaces feed state. |
| Likelihood→opacity mapping looks wrong | UX (R2) | Pure function + unit tests + UI tuning slider; default curve documented in 04 §S2. |
| Scope creep ("and so on", "more monitoring systems") | Delay | Phases 1–4 cover the explicit asks; monitoring extras are Phase 5 and independently shippable. |
| Frontend build in CI slows Rust pipeline | CI time | Keep `web/` checks in a separate job/path filter; Rust jobs untouched. |
| Commercial licensing (TradingView Advanced Charts) | Legal/cost | Chosen stack is Lightweight Charts (Apache-2.0) + own datafeed — no license needed (research §3.2). |

## 5. Definition of done (issue #14)

- [x] Issue data collected into `docs/case-studies/issue-14/` (R8) — **this PR**
- [x] Deep case-study analysis with online research (R9) — **this PR**
- [x] List of each and all requirements (R10) — **this PR**
- [x] Solutions + solution plans per requirement with library survey (R11) — **this PR**
- [x] Single draft PR, single working session, CI/CD fully green (R12) — **this PR**
- [x] Implementation in the same PR as the docs (review request): R1–R6 delivered
  (web view, likelihood stripes, dashed projection to resolution horizon, R4
  p10/p90 overlays, R5 live Binance prices + Manifold venue, R6 bot monitoring
  panels + chart markers) plus metrics/health monitoring systems — **PR #15**.
  Re-review findings were verified against the live server and fixed: the price
  line and its overlays stay inside the viewport (price history and stripe
  columns share one time-bucket grid), `--monitor-live-prices` history is
  deduplicated per timestamp, Manifold probabilities use `ids[]` batch params,
  and the browser stream adapters parse the venues' real frames (Binance USDT
  trade stream, Kraken array-pair ticker, Coinbase `match`/`last_match`,
  Bitfinex batched trades).
- [x] Remaining requirement gaps closed — **PR #16** (this branch): Polymarket
  venue + multi-venue aggregation (REQ-005/018), venue-provided time+price
  history (REQ-013), time-varying p10/p50/p90 overlay (REQ-014), chart fed by
  the live venue stream (REQ-017), configured-account monitoring + strategy
  decision log (REQ-019/023), and `docs/monitoring/` stack artifacts
  (REQ-024). Per-requirement status:
  [`requirements/status.md`](requirements/status.md).

## 6. PR logistics for this documentation + implementation PR

- Branch: `issue-14-<12 hex>` (repo convention, see 01-issue-data.md §4.5).
- PR: **draft**, titled `feat: web view for monitoring prices vs prediction
  markets (issue #14)`, body references `Refs #14` (the PR delivers docs *and*
  implementation; the issue stays open until the reviewer confirms).
- CI expectations: changelog fragment present; lint/test/build/browser-smoke
  must pass — verified green locally before pushing.
- Marked ready for review once CI is fully green and the review feedback is
  addressed.