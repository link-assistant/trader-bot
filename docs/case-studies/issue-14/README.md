# Case Study: Issue #14 — Web View for Monitoring Prices Against Prediction Markets

> **Issue:** [link-assistant/trader-bot#14](https://github.com/link-assistant/trader-bot/issues/14)
> **Title:** "We need to add web view for monitoring of prices against prediction markets and also add more monitoring systems"
> **Labels:** `documentation`, `enhancement` · **Type:** Feature · **Opened:** 2026-12-09 by @konard
> **Case study collected:** 2026-12-12

This folder contains the deep case study required by the issue itself: collected
issue data, an exhaustive requirements list, online research into prediction-market
APIs and charting libraries, and proposed solutions and solution plans for every
requirement, including a survey of known existing components/libraries.

## Documents in this folder

| Document | Contents |
| --- | --- |
| [01-issue-data.md](01-issue-data.md) | Raw data collected about the issue: metadata, verbatim body, repository context at collection time, and baseline CI verification. |
| [02-requirements.md](02-requirements.md) | Exhaustive list of every requirement extracted from the issue (R1–R12), each with its source quote and acceptance criteria. |
| [03-research.md](03-research.md) | Online research findings: prediction-market APIs (Polymarket, Kalshi, Manifold, PredictIt), crypto exchange real-time feeds (Binance), TradingView charting capabilities, React ecosystem, and monitoring stacks — with sources and fetch dates. |
| [04-solutions.md](04-solutions.md) | Proposed solution and solution plan for each requirement, mapping candidates onto existing repository components (`ExchangeProvider`, `domain`, `strategy`, `simulator`) and surveying existing libraries. |
| [05-implementation-plan.md](05-implementation-plan.md) | Phased implementation roadmap, testing strategy, CI/CD impact analysis, and risks. |
| [requirements/](requirements/README.md) | **Granular delivery tracking** (REQ-001…REQ-033): atomic requirements, acceptance criteria, evidence, dependencies, history, decisions, and open issues. This is the status source of truth. |

## Executive summary

The issue asks for a **React.js web view built on top of a TradingView chart
component** that:

1. Overlays **prediction-market-implied price ranges** on live crypto price
   charts, rendered as **blue horizontal stripes** whose opacity encodes
   likelihood;
2. Extends the trend line as a **dashed/dotted projection** toward those likely
   ranges, using the **time+price data** that prediction markets natively carry
   (min/max price at time);
3. Aggregates **real-time data from crypto exchanges and prediction markets
   worldwide**;
4. Adds a **bot monitoring view** (how the bot trades, which orders are planned);
5. Adds **more monitoring systems** overall.

Research conclusion (details in [03-research.md](03-research.md) and
[04-solutions.md](04-solutions.md)):

- **Charting:** TradingView's open-source **Lightweight Charts v5.x** covers every
  visual requirement natively — `LineType.Dashed`/`Dotted` for the projection,
  `PriceLineOptions` for range boundaries, an official **Heatmap Series plugin**
  (blue color ramp, per-time price-range cells) for the stripes, **Custom
  Series** for min/max-at-time range bands, **panes** for multi-panel layouts,
  and the **Series Markers plugin** for order/planned-order annotations. The
  commercial *Advanced Charts* library is **not** required (and would need a
  datafeed license for custom data).
- **Prediction-market data:** Polymarket (Gamma/CLOB/Data APIs + unified TS/Python
  SDKs, price-history buckets, real-time market streams), Kalshi (REST/WebSocket/FIX
  + official SDKs), and Manifold (`api.manifold.markets/v0`, batch probability
  endpoint) all expose the time+price data the issue describes. PredictIt's public
  market-data endpoint exists but was unreachable from the collection environment.
- **Real-time crypto data:** Binance WebSocket streams (kline, bookTicker,
  aggTrade, depth, combined streams) provide the live exchange feed; the repo's
  `BinanceAdapter` is currently a placeholder whose documented TODO is exactly
  "implement market data streaming (WebSocket)".
- **Backend fit:** the existing Rust crate already has the right seams —
  `ExchangeProvider` for exchanges, `domain::PlannedOrder`/`PlannedOrders` and
  `Order`/`OrderStatus` for the monitoring view, and `SimulatedExchange` for
  offline development of the web view. A new `prediction` module plus an `axum`
  HTTP/WebSocket service would expose everything to the React frontend.

This PR delivers **both** the case-study documentation required by the issue
**and** the first working implementation slice:

- `src/prediction/` — `PredictionMarketProvider` trait, live `ManifoldProvider`,
  `SimulatedPredictionProvider`, and likelihood-band computation (Phase 1 core).
- `src/monitoring/` — `axum` JSON API + embedded React frontend, refresh loop,
  shared state (Phase 3 core).
- `web/` — React 18 + Lightweight Charts 5.4 view with blue likelihood stripes,
  dashed trend-line continuation, 24h high/low overlays, and a planned-orders
  panel (Phase 4 core).
- `--monitor` CLI mode running the whole view with simulated data.
- GitHub Pages demo — `.github/workflows/pages.yml` deploys the static `web/`
  view to <https://link-assistant.github.io/trader-bot/>; when no live API is
  reachable the view falls back to the committed deterministic demo payload
  (`web/data/overview.json`, regenerated with `--monitor-export <path>`) and
  shows a "demo" badge.

The remaining phases (Polymarket/Kalshi providers, WebSocket streaming,
Binance adapter completion) stay planned in
[05-implementation-plan.md](05-implementation-plan.md), which now tracks the
implementation status of every step.