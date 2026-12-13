# 04 — Proposed Solutions and Solution Plans

One solution section per feature requirement (S1–S7 ↔ R1–R7). Each section gives
the proposed solution, alternatives considered (with existing components/libraries
checked), and a concrete solution plan. Process requirements R8–R12 are satisfied
by this case-study folder itself (see [02-requirements.md](02-requirements.md)).

## 0. Target architecture (shared by all sections)

```text
                        ┌─────────────────────────────────────────────┐
                        │              React.js web view              │
                        │  Lightweight Charts (TradingView, Apache-2) │
                        │  - price chart + blue likelihood stripes    │
                        │  - dashed/dotted projection                 │
                        │  - min/max-at-time range bands              │
                        │  - bot orders / planned orders markers      │
                        └───────────────▲─────────────────────────────┘
                            REST (JSON) │  WebSocket (push updates)
                        ┌───────────────┴─────────────────────────────┐
                        │        axum monitoring/API service          │
                        │  /api/markets  /api/ranges  /api/orders     │
                        │  /api/plan     /ws/stream   /metrics        │
                        └───────────────▲─────────────────────────────┘
                        ┌───────────────┴─────────────────────────────┐
                        │              trader-bot crate               │
                        │  ExchangeProvider (existing)                │
                        │  PredictionMarketProvider (new trait)       │
                        │  domain::{Order, PlannedOrders, Wallet}     │
                        │  strategy::{BalancerEngine, …}              │
                        │  simulator::SimulatedExchange (offline dev) │
                        └───────────────▲─────────────────────────────┘
              ┌─────────────┬───────────┴───────────┬─────────────────┐
        Binance WS     Polymarket API        Kalshi API          Manifold API
        (kline,        (Gamma/CLOB/Data,     (REST/WS,           (v0 batch
         bookTicker)    price history)        no-auth data)       probabilities)
```

New crate modules: `prediction` (venue-agnostic provider trait + adapters) and
`server` (axum API). New top-level `web/` directory for the React app. Existing
modules are extended, not rewritten.

## S1 (R1) — Prices vs prediction-market likely ranges

**Solution.** Add a `PredictionMarketProvider` trait in a new `prediction`
module, mirroring the existing `ExchangeProvider` pattern (`src/exchange/provider.rs`):

```rust
#[async_trait]
pub trait PredictionMarketProvider: Send + Sync {
    fn id(&self) -> &str;                       // "polymarket" | "kalshi" | …
    async fn list_price_range_markets(&self, underlying: &str)
        -> ExchangeResult<Vec<PriceRangeMarket>>;   // e.g. underlying = "BTC"
    async fn get_range_distribution(&self, market_ids: &[&str])
        -> ExchangeResult<RangeDistribution>;        // buckets + probabilities
}
```

`PriceRangeMarket` carries venue, question, resolution time, and outcome price
bounds; `RangeDistribution` is a list of `{ min_price, max_price, probability,
as_of }` buckets. A `RangeAggregator` merges distributions across venues
(weighted by liquidity/volume) into one "currently likely" distribution.

**Libraries checked.** Polymarket unified SDK is TypeScript/Python only — for
Rust we call the REST APIs directly with `reqwest` (Gamma for discovery, Data API
for history) and `tokio-tungstenite` for streams; Kalshi has official Python/TS
SDKs but likewise a documented REST/WS API usable from Rust. No Rust prediction-market
crate exists in the ecosystem worth adopting; the trait + reqwest approach matches
the repo's existing adapter style.

**Plan.**
1. Define `prediction` types (`PriceRangeMarket`, `RangeBucket`, `RangeDistribution`)
   with serde; unit-test serialization against captured API samples.
2. Implement `PolymarketProvider` (Gamma market search for "BTC …" markets; parse
   outcome token prices as probabilities).
3. Implement `KalshiProvider` and `ManifoldProvider` (Manifold first — cheapest:
   one batched `GET /v0/market-probs` call for up to 100 markets).
4. Implement `RangeAggregator` + tests with a `SimulatedPredictionMarket` (mirroring
   `SimulatedExchange`) so the feature is testable offline.
5. Expose `GET /api/ranges?underlying=BTC` via axum.

## S2 (R2) — Blue horizontal stripes, opacity = likelihood

**Solution.** Render each `RangeBucket` as a horizontal band on the price axis.
Two viable renderers, both on Lightweight Charts:

- **Option A (recommended): official Heatmap Series plugin** (TradingView, v1.0.0,
  works with lightweight-charts ^5.0.0). It draws "a column of colored price-range
  cells per time point" — feed it buckets per timestamp with a **blue color ramp**
  where alpha ∝ probability. Stripes then evolve over time naturally (a bucket
  that gains probability becomes more opaque), satisfying "less transparent =
  more likely" with zero custom drawing code.
- **Option B: Custom Series primitive** (`ICustomSeriesPaneRenderer`) drawing
  filled rectangles `rgba(33, 150, 243, α)` per bucket. Full control (e.g. stripes
  only in the future region), more code.

Default opacity curve (tunable): `α = α_min + (α_max − α_min) · p`, with
`α_min = 0.08`, `α_max = 0.85`, `p` the bucket probability normalized across
buckets — so the most likely bucket is clearly dominant while low-probability
buckets remain visible. Hue fixed at blue (`#2196F3` family) per the issue.

**Alternatives checked.** `PriceLineOptions` pairs (top/bottom boundary lines)
mark ranges but cannot encode likelihood as fill opacity; Area series with
`toPrice` gives one band, not many. Heatmap plugin is the only existing component
that solves "colored price-range cells with intensity" directly.

**Plan.**
1. Prototype both options in a standalone `web/` Vite app against
   `SimulatedPredictionMarket` data.
2. Choose A unless stripe-region control (future-only, per-venue stacking) proves
   necessary, then fall back to B.
3. Implement the probability→alpha mapping as a pure function with unit tests
   (boundary cases p=0, p=1, single bucket).

## S3 (R3) — Dashed/dotted trend continuation toward likely stripes

**Solution.** A second **Line series** holding the projection: starts at the last
real price/time, extends forward to the market horizon(s), aimed at the centroid
(or weighted median) of the high-likelihood buckets. Rendered with
`lineType: LineType.Dashed` (or `Dotted`) — native Lightweight Charts support, no
plugin. Optionally draw the projection as a **fan** (two dashed lines to the min
and max of the likely range) to show uncertainty; the fan's spread comes straight
from S1's distribution.

**Time-frame compliance.** The projection's end time = the resolution/close time
of the source markets (Polymarket `end_date`, Kalshi `close_time`, Manifold
`closeTime` — all verified in research §1). When venues disagree on horizons,
render one dashed segment per horizon bucket.

**Alternatives checked.** No chart library needed beyond Lightweight Charts;
TradingView widgets/Advanced Charts cannot add custom dashed projections to our
own data without licensing. `LineStyle`/`LineType` enums verified in the v5.4 API
reference.

**Plan.**
1. Implement projection math as a pure Rust function in `prediction`
   (`project_trend(last_price, distribution, horizons) -> Vec<PricePoint>`) with
   unit tests (flat distribution → horizontal projection; skewed → toward mode).
2. Serve it in the `/api/ranges` payload; render as dashed Line series in React.
3. Add a UI toggle: dashed vs dotted, fan vs single line.

## S4 (R4) — Min/max price at time from time+price market data

**Solution.** Consume the venues' historical time series and draw a **range band
per timestamp**:

- Polymarket: `data-api.polymarket.com/v2/prices-history` bucketed points
  (verified: `timestamp`, `price`, `resolutionSeconds`; 60–86400 s buckets;
  retention floors documented in research §1.1). For a "BTC above X by date D"
  market, the YES-token price *is* P(BTC > X); combining several strike markets
  yields a probability distribution over strikes at each timestamp → min/max of
  the likely band at time *t*.
- Manifold: probability history via bets/trades feed (per-bet timestamps) or
  polling `market-probs` and storing our own series.
- Kalshi: candlestick/trade history endpoints (details pending docs re-fetch —
  research §6).

Rendering: **Custom Series** drawing a vertical range segment (min→max of the
likely band) at each timestamp, or a stepped Area pair (`top`/`bottom` series with
`AutoscaleInfoProvider` keeping the band in view). Historical bands render in a
muted blue; the current/future band uses the S2 stripe styling.

**Alternatives checked.** Heatmap plugin (S2 Option A) also visualizes this as
cells; the custom-series band gives precise min/max semantics the issue asks for.

**Plan.**
1. Add `history.rs` to `prediction`: fetch + normalize bucketed histories into
   `Vec<RangePoint { time, min_price, max_price, p }>`.
2. Cache snapshots (the crate already uses `RwLock` state in adapters) to avoid
   re-fetching; respect Polymarket bucket/retention rules.
3. Render bands in React; add time-range sync between the band series and the
   main candlestick series (same `UTCTimestamp` axis).

## S5 (R5) — Real-time crypto + worldwide prediction-market data

**Solution.** Two ingestion paths behind the existing abstraction style:

- **Exchange side:** complete the `BinanceAdapter` TODO ("implement market data
  streaming (WebSocket)") using `tokio-tungstenite`: subscribe to
  `btcusdt@bookTicker` (current price), `btcusdt@kline_1m` (candles), and combined
  streams as needed; push updates into a broadcast channel consumed by both the
  strategies and the web API. Reconnection with exponential backoff; respect the
  documented connection/message limits (research §2.1).
- **Prediction side:** `PredictionMarketProvider` implementations (S1) —
  WebSocket for Polymarket market stream and Kalshi WS; polling for Manifold
  (batch endpoint, 500 req/min limit → poll ≤1/min comfortably).
- **Fan-out:** the axum `/ws/stream` endpoint broadcasts a unified event envelope
  `{ kind: PriceTick | Candle | RangeUpdate | OrderEvent, … }` to all browser
  clients; REST endpoints serve initial snapshots.

**Libraries checked.** Binance WS stream catalog verified (research §2.1);
Polymarket market stream verified (research §1.1); no existing Rust crate wraps
all venues — the trait + per-venue adapter is the honest approach and matches
`src/adapters/` conventions.

**Plan.**
1. `prediction/stream.rs`: WS client supervisor (reconnect, backoff, heartbeat).
2. Binance WS ingestion in `adapters/binance.rs` behind a `MarketDataFeed` handle.
3. axum `/ws/stream` with per-client subscription filters (symbol, venue).
4. Offline mode: `SimulatedExchange` + `SimulatedPredictionMarket` feed the same
   envelope shape so the UI works without network (also used in CI tests).

## S6 (R6) — Bot monitoring view (trades + planned orders)

**Solution.** Expose the crate's existing domain types over the API and render
them on the chart:

- `GET /api/orders?account=…` → `Vec<Order>` (status lifecycle: Pending →
  Submitted → PartiallyFilled → Filled / Cancelled / Rejected / Expired — all
  already modeled in `src/domain/order.rs`, serde-ready).
- `GET /api/plan` → `PlannedOrders` (grouped by account, buy/sell totals,
  per-order `estimated_price`, `current_percent → target_percent`, `reason`) —
  exactly the `--plan` mode output of `src/domain/plan.rs`, surfaced as JSON
  instead of CLI text.
- `GET /api/wallet`, `GET /api/positions` → `Wallet`/`Position` snapshots.
- WebSocket `OrderEvent` pushes on every status transition (the strategies already
  produce `StrategyDecision`s; add a `tracing`-backed event hook).

**Chart rendering:** Lightweight Charts **Series Markers plugin** —
`createSeriesMarkers` with `SeriesMarkerPrice` places order markers at the right
price/time on the candlestick chart: executed orders as solid markers (color by
direction), **planned orders as hollow/dashed markers** with the `reason` in the
tooltip. A side panel (React table, or a second chart **pane** via `IPaneApi`)
lists planned orders with current→target percentages.

**Libraries checked.** Markers plugin verified in the v5.4 plugin catalog
(research §3.1); no third-party "bot monitoring" component fits the crate's
domain model — existing types + markers plugin cover it.

**Plan.**
1. Add read-only API handlers serializing existing domain types (no new domain
   logic; `PlannedOrders` already serializes).
2. Add an event broadcast hook where orders change status.
3. React: orders panel + marker overlay; planned-order tooltips.
4. Extend `SimulatedExchange` scenarios to emit order events for UI testing.

## S7 (R7) — React.js on top of a TradingView component

**Solution.** `web/` directory: **Vite + React 18/19 + TypeScript** app using
**`lightweight-charts`** (TradingView's open-source chart library, Apache-2.0)
directly behind a custom `useLightweightChart` hook.

**Components/libraries checked:**

| Candidate | Verdict |
| --- | --- |
| `lightweight-charts` v5.4 | ✅ **Chosen.** TradingView-made, Apache-2.0, native dashed/dotted lines, price lines, custom series, panes, official heatmap + markers plugins; our own data needs no datafeed license. |
| TradingView Advanced Charts (`charting_library`) | ❌ Commercial license + custom datafeed required; overkill. |
| TradingView widgets / `react-ts-tradingview-widgets` v1.2.8 | ❌ Embedded iframes can't render custom overlays (stripes, projections); React 17/18/19 support is fine but the widget model doesn't fit R2–R4. |
| `lightweight-charts-react` v0.0.2 | ❌ Stale (2019, React 16 peer deps); a ~50-line custom hook is safer. |

**Plan.**
1. Scaffold `web/` (Vite React-TS); add `lightweight-charts` + the heatmap and
   markers plugins from the official catalog.
2. `useLightweightChart` hook: create chart, manage series lifecycle, resize
   observer, cleanup.
3. Data layer: REST snapshot fetch + WS subscription hook with reconnect.
4. Compose panels: main price chart (stripes + projection + bands + order
   markers), bot panel (orders/plan tables), settings (venue toggles, alpha curve).
5. Build output served by axum (or a static dev server proxying `/api`) — one
   deployable artifact; keep the Rust crate build independent (CI unaffected).

## Cross-cutting: "more monitoring systems" (issue title)

- **Metrics:** `metrics-exporter-prometheus` at `/metrics` — counters/gauges for
  orders placed/filled/rejected, feed latency per venue, WS reconnects, strategy
  decisions, API request rates.
- **Health:** `/healthz` (process) and `/readyz` (per-feed connectivity).
- **Logs:** existing `tracing` stack with JSON formatter; spans around order
  lifecycle and feed messages.
- **Dashboards/alerts:** Grafana + Alertmanager (standard stack; research §5) —
  out of crate code, provided as documented dashboards in `docs/monitoring/`
  when implemented.