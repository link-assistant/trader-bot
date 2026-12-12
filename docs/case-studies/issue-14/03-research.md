# 03 — Online Research Findings

Research performed on **2026-12-12** via direct documentation fetches (the
`websearch` tool was unavailable — HTTP 403 — so every fact below is tied to a
fetched source or explicitly marked as general ecosystem knowledge).

## Source index

| # | Source | URL | Status |
| --- | --- | --- | --- |
| S1 | Polymarket docs — overview & SDKs | https://docs.polymarket.com/ (llms.txt index) | ✅ fetched |
| S2 | Polymarket docs — Real-Time Data | https://docs.polymarket.com/market-data/realtime-data.md | ✅ fetched |
| S3 | Polymarket docs — Price History (search API) | https://docs.polymarket.com/.well-known/search?q=price+history → /market-data/prices-order-books | ✅ fetched |
| S4 | Kalshi docs — index & introduction | https://docs.kalshi.com/llms.txt, https://docs.kalshi.com/ | ✅ fetched (later pages timed out) |
| S5 | Manifold API docs (raw source) | https://raw.githubusercontent.com/manifoldmarkets/manifold/main/docs/docs/api.md | ✅ fetched |
| S6 | PredictIt API | https://api.predictit.org/api/marketdata/all/, https://www.predictit.org/markets/api | ❌ 403 / transport error |
| S7 | Binance WebSocket streams | https://raw.githubusercontent.com/binance/binance-spot-api-docs/master/web-socket-streams.md | ✅ fetched |
| S8 | TradingView Lightweight Charts docs v5.4 | https://tradingview.github.io/lightweight-charts/ (+ /plugins, /docs/api) | ✅ fetched |
| S9 | TradingView heatmap-series plugin | https://tradingview.github.io/lightweight-charts/plugins/heatmap-series | ✅ fetched |
| S10 | npm registry — react-ts-tradingview-widgets | https://registry.npmjs.org/react-ts-tradingview-widgets/latest | ✅ fetched |
| S11 | npm registry — lightweight-charts-react | https://registry.npmjs.org/lightweight-charts-react/latest | ✅ fetched |
| S12 | Grafana OSS overview | https://grafana.com/oss/grafana/ | ✅ fetched (docs subpages initially timed out; overview fetched later) |
| S13 | Prometheus overview | https://prometheus.io/docs/introduction/overview/ | ✅ fetched |

## 1. Prediction-market APIs (R1, R4, R5)

### 1.1 Polymarket (S1, S2, S3)

- **APIs:** Gamma API (`gamma-api.polymarket.com/markets`) for market/event
  discovery; CLOB API (`clob.polymarket.com`, Polygon chain 137) for order books
  and trading; Data API for analytics/history.
- **Official SDKs:** unified TypeScript SDK `@polymarket/client` and Python SDK
  `polymarket` (`PublicClient` for unauthenticated reads, `SecureClient` for
  trading). Public reads need **no auth** — ideal for a monitoring view.
- **Real-time data (S2):** a **market stream** keeps order book and trading state
  in sync without polling; separate authenticated **real-time order updates**
  for one's own orders/trades.
- **Price history (S3) — the key finding for R4:**
  `GET https://data-api.polymarket.com/v2/prices-history?token_id=…&interval=1d&bucket_seconds=3600`
  returns `PriceHistoryPoint { timestamp (epoch ms), price (decimal string),
  resolutionSeconds }`, oldest first, cursor-paginated. Bucket widths 60–86400 s;
  explicit ranges span ≤15 days; retention floors: 1-minute data ≥7 days,
  5-minute ≥60 days, 30-minute ≥90 days; 3-hour and 12-hour data permanent.
  This is exactly "data on both time and price" that the issue describes.
- **Other market-data reads:** order books (single/batch), midpoints, spreads,
  last-trade prices, mark-price history (bucketed, ≤1000 entries/request).
- **Market model:** binary/outcome tokens with prices in [0,1] interpreted as
  implied probabilities; markets carry resolution dates → natural mapping to
  "likely price range by time T".

### 1.2 Kalshi (S4)

- **APIs:** Predictions APIs for event-contract markets via **REST, WebSocket,
  and FIX**; separate Perps (margin) APIs.
- **Official SDKs:** Python and TypeScript.
- **Market data without authentication** is explicitly supported (Quick Start:
  Market Data) — usable for a monitoring view without accounts.
- **MCP server** exists for AI-assistant integration (not needed here, but
  confirms active API investment).
- Environments: distinct REST/WebSocket base URLs for production and demo
  (page listed in the docs index; content not fetched due to a timeout).
- Kalshi markets are dollar-denominated event contracts (e.g. "BTC above $X on
  date D") → direct price-range semantics, no probability→price conversion needed.

### 1.3 Manifold (S5)

- **Base URL:** `https://api.manifold.markets/v0` (migrated from
  `manifold.markets/api`; old domain will disappear). API is **alpha** — may
  break.
- **Read endpoints (no auth):** `GET /v0/markets`, `GET /v0/market/[id]`,
  `GET /v0/search-markets`, `GET /v0/market/[id]/prob`, and crucially
  `GET /v0/market-probs?ids[]=…` — **batch probabilities for up to 100 markets in
  one request** (1 s cache). Great for polling many ranges cheaply. The ids must
  be repeated `ids[]` parameters (verified live: a bare `ids` scalar — even a
  single id — is rejected with HTTP 400).
- **Market model:** `probability` (0–1), `closeTime`/`createdTime` (Unix ms),
  `outcomeType` incl. `BINARY`, `MULTIPLE_CHOICE`, `NUMERIC`/`PSEUDO_NUMERIC`
  (with `min`, `max`, `isLogScale` — numeric markets literally encode a price
  range!), `mechanism` (`cpmm-1`, `dpm-2`), volume fields.
- **Trading:** `POST /v0/bet` supports **limit orders** via `limitProb` (0.01–0.99)
  with expiry — the bot could eventually trade these too.
- **Rate limit:** 500 requests/min per IP. **Licensing:** bots/automated trading
  explicitly permitted; commercial AI-training use requires a data license.

### 1.4 PredictIt (S6)

- Both `www.predictit.org/markets/api` and `api.predictit.org/api/marketdata/all/`
  were **unreachable from the collection environment** (403 / transport error).
- General knowledge (unverified this session): PredictIt exposes a public,
  key-less JSON endpoint `GET https://api.predictit.org/api/marketdata/all/`
  returning markets with contracts carrying `lastTradePrice`, `yesBuyOrder`,
  `noBuyOrder`, and market close dates. Treat as "candidate source, verify
  reachability before implementing".

### 1.5 Synthesis for R1/R4/R5

All three reachable venues provide time+price (or time+probability) data with
resolution/close dates. A venue-agnostic **`PredictionMarketProvider`** abstraction
mirroring the existing `ExchangeProvider` trait is the right backend seam;
Polymarket's bucketed price-history endpoint and Manifold's batch-probability
endpoint are the cheapest ways to get "min/max price at time" series.

## 2. Real-time crypto exchange data (R5)

### 2.1 Binance WebSocket streams (S7)

Verified stream list (Spot API docs):

- **Kline/Candlestick streams** (UTC and timezone-offset variants) — OHLC time
  series for the main chart.
- **Trade / Aggregate Trade streams** — tick-by-tick prints.
- **Book Ticker stream** — best bid/ask + last price per symbol (cheap "current
  price" feed).
- **Partial / full order-book depth streams** (diff stream with periodic snapshots).
- **Mini Ticker / Individual Symbol Ticker / Original Ticker / Symbol Order Book
  Imbalance** streams.
- **Combined streams:** one connection multiplexes many streams
  (`/stream?streams=a/b/c`); live subscribe/unsubscribe messages; listing and
  property endpoints.
- **Operational limits:** per-connection incoming/outgoing message limits,
  24-hour connection limits, server-shutdown notices, ping/pong keepalive;
  user-data streams require a `listenKey` with keepalive.

Other exchanges (OKX, Bybit, Coinbase) offer equivalent WS feeds; Binance is the
repo's existing adapter target (`src/adapters/binance.rs`), whose TODO list
already says "implement market data streaming (WebSocket)".

## 3. TradingView charting capabilities (R2, R3, R4, R7)

### 3.1 Lightweight Charts v5.4 (S8) — open-source TradingView library

Verified API surface relevant to the issue:

- **Series types:** Line, Area, Baseline, Bar, Candlestick, Histogram, **Custom**.
- **`LineStyle` / `LineType` enums** — `Solid`, `Dashed`, `Dotted` → the
  dashed/dotted trend continuation (R3) is a native one-line option
  (`lineType: LineType.Dashed`).
- **`PriceLineOptions` / `CreatePriceLineOptions` / `IPriceLine` /
  `IPriceScaleApi`** — horizontal price lines with custom color/width/line style
  → range boundaries (R2/R4) without a plugin.
- **`AutoscaleInfoProvider`**, **`PriceToCoordinateConverter`**, **`DrawingUtils`**
  — programmatic coordinate mapping for custom overlays.
- **Custom series:** `ICustomSeriesPaneRenderer`, `ICustomSeriesPaneView`,
  `CustomStyleOptions`, `CustomBarItemData` → arbitrary canvas drawing (e.g.
  per-time min/max range bands, R4) with full control.
- **Panes:** `IPaneApi`, `LayoutPanesOptions`, `PaneAttachedParameter` →
  multi-panel layouts (price chart + probability histogram + bot activity).
- **Plugins (official catalog, 19 plugins: 13 series types, 2 drawing tools,
  3 overlays, 1 UX/a11y):**
  - **Heatmap series (S9)** — "draws a column of colored price-range cells per
    time point, such as a volume or order book heatmap"; official, v1.0.0,
    works with lightweight-charts ^5.0.0 → ideal for the **blue stripes with
    opacity = likelihood** (R2) as a time-evolving probability heatmap.
  - **Series markers** (`createSeriesMarkers`, `SeriesMarkerPrice`,
    `SeriesMarkerBar`, up/down markers plugin) → annotate executed/planned
    orders on the chart (R6).
  - **Text/image watermarks**, yield-curve chart, accessibility plugin.
- **Licensing:** Apache-2.0, free for commercial use — no datafeed license
  needed because we feed our own data.

### 3.2 TradingView Advanced Charts / Widgets (R7 trade-offs)

- **Advanced Charts (`charting_library`)** requires a commercial agreement and a
  custom **datafeed** implementation for non-TradingView data — heavyweight for
  this use case.
- **TradingView widgets** (embedded iframes) cannot render custom overlays like
  probability stripes → insufficient for R2–R4.
- **Conclusion:** "TradingView component" is satisfied by **Lightweight Charts**
  (built and maintained by TradingView, used in their products), which supports
  every visual requirement natively.

### 3.3 React ecosystem (R7)

- **`react-ts-tradingview-widgets` v1.2.8** (S10): React component library for
  TradingView *widgets*; peer deps React 17/18/19; ISC license. Useful only if
  embedded widgets are wanted — not for custom overlays.
- **`lightweight-charts-react` v0.0.2** (S11): stale (published 2019, peer
  React ^16.8.6) → **not recommended**.
- **Recommendation:** use `lightweight-charts` directly behind a thin custom
  React hook (`useLightweightChart`) — full control over custom series, panes,
  and plugins; no wrapper staleness risk. General ecosystem knowledge: Vite +
  React 18/19 + TypeScript is the standard scaffold; the frontend can live in a
  `web/` directory of this repo and be built separately from the Rust crate.

## 4. Backend libraries for the Rust crate (R5, R6 — general ecosystem knowledge)

Not fetched this session; all are mature, widely used crates compatible with the
crate's existing dependency set (tokio, serde, rust_decimal, chrono, tracing):

- **`axum`** — HTTP + WebSocket server for the monitoring API (tokio-based).
- **`tokio-tungstenite`** — WebSocket client for Binance/Polymarket/Kalshi streams.
- **`reqwest`** — async HTTP client for REST polling (Gamma, Manifold, Kalshi).
- **`metrics` + `metrics-exporter-prometheus`** — Prometheus metrics export.
- **`tracing` / `tracing-subscriber`** — already dependencies; add JSON output
  and span metrics for observability.
- **`opentelemetry`** — optional distributed tracing.
- **`serde`/`serde_json`/`rust_decimal`/`chrono`** — already present; the API
  DTOs and domain types serialize natively (`Order`, `PlannedOrder` already
  derive `Serialize`/`Deserialize`).

## 5. Monitoring systems (title: "add more monitoring systems")

Verified from fetched sources (S12, S13):

- **Prometheus** (S13): open-source monitoring/alerting toolkit (CNCF, Apache-2.0);
  collects numeric time series with a multi-dimensional data model (metric name +
  key/value labels), PromQL query language, pull-based HTTP scraping with service
  discovery, autonomous standalone servers, and an **Alertmanager** component for
  alerts. Fits "recording any purely numeric time series" — order counts, feed
  latency, error rates — and explicitly *not* suited for 100%-accuracy billing
  data (fine for monitoring). Client libraries exist for instrumenting apps;
  exporters pattern for services.
- **Grafana** (S12): open-source dashboards/visualization ("single pane of glass",
  150+ plugins, 1.5M+ active installs); visualizations include time series,
  **heatmaps**, and 3D charts; "observability as code" (dashboards/alerts versioned
  in the pipeline); LGTM stack (Loki logs, Grafana, Tempo traces, Mimir metrics).
  Grafana can embed external panels — the React web view can be linked/embedded
  from a Grafana dashboard.
- **Fit for trader-bot:** expose `/metrics` from the axum service (Prometheus text
  format via `metrics-exporter-prometheus`), scrape with Prometheus, visualize in
  Grafana, alert via Alertmanager. Dashboards for: order flow (placed/filled/
  rejected), strategy decisions, P&L, per-venue feed latency, WS reconnect counts,
  API request rates.
- **Health/readiness endpoints** (`/healthz`, `/readyz`) reporting per-feed
  connectivity (exchange WS, each prediction venue).
- **Structured logging** via the existing `tracing` stack; optional OTel traces
  for order lifecycle.
- The repo's CI already provides build/test observability; runtime monitoring is
  the gap this fills.

## 6. Research gaps / follow-ups

1. PredictIt reachability and exact response schema — verify before implementing.
2. Kalshi WebSocket channel names and candlestick endpoint details — docs timed
   out; re-fetch when reachable.
3. Polymarket market→price-range mapping for BTC (which markets/slugs to track)
   — needs a product decision on venue/market selection.
4. Likelihood→opacity calibration (R2): mapping raw probabilities to stripe
   alpha needs visual tuning; propose a default curve in §S2 of the solutions.