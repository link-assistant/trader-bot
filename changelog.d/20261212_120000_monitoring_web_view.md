---
bump: minor
---

### Added
- Monitoring web view for exchange prices vs prediction markets (issue #14)
  - `prediction` module with `PredictionMarketProvider` trait, a live Manifold
    provider (batched `market-probs` lookups, strike extraction from market
    questions), and a simulated provider that jitters probabilities per refresh
  - Strike-based `RangeDistribution` model: prediction snapshots are treated as
    survival-function samples over price, bucketed into a normalized likelihood
    distribution so binary "above $X" markets contribute stripes across the
    whole price range
  - `monitoring` module with an axum JSON API (`/api/v1/overview`, `/prices`,
    `/history`, `/predictions`, `/bands`, `/band-history`, `/ranges`, `/orders`,
    `/trading`, `/health`, `/metrics`) and an embedded React + Lightweight
    Charts frontend served from `web/` (no build step)
  - Chart view renders the prediction likelihood distribution as blue horizontal
    stripes whose opacity reflects probability, a dashed trend-line continuation
    toward the most likely outcome spanning the markets' resolution horizon,
    p10/p90 price-at-time overlays derived from the prediction distribution
    (R4), 24h high/low overlays, and buy/sell trade markers on the price line
    (R6)
  - Bot monitoring panels: wallet summary, open positions with unrealized PnL,
    order activity with status pills, and planned orders with buy/sell totals
  - Feed health reporting (`/api/v1/health`) with per-feed connectivity,
    staleness and last error, plus Prometheus text metrics (`/api/v1/metrics`)
  - `--monitor` CLI mode with `--monitor-bind`, `--monitor-port`,
    `--monitor-interval`, `--monitor-venue` (simulated|manifold),
    `--monitor-market SLUG[=SYMBOL]` (repeatable), `--monitor-cors` (off by
    default) and `--monitor-live-prices` (live Binance tickers, R5); monitor
    mode runs the real rebalance engine so orders/wallet/positions are live
  - GitHub Pages demo: `.github/workflows/pages.yml` deploys the static `web/`
    view; the frontend resolves its API base (`?api=` query param,
    `window.TRADER_BOT_API_BASE`, or same-origin default) and falls back to a
    committed deterministic demo payload with a "demo" badge when no live API
    is reachable
  - `--monitor-export <path>` CLI flag generating `web/data/overview.json`
    through the same `OverviewResponse` shape as the live `/api/v1/overview`
    from a fixed reference time (deterministic, equality-tested against the
    committed file); the server also serves it at `/data/overview.json`
  - CI: module-aware JS syntax check in the lint job and a `browser-smoke` job
    (headless Chrome via puppeteer-core) asserting the chart canvas renders,
    no console errors occur, and the rendered price line (first and last
    points) is inside the chart's visible range, against both the live server
    and the static demo
- Case study documentation for issue #14 in `docs/case-studies/issue-14/`

### Changed
- MSRV raised to 1.85 (required by current tokio); README documents the
  `--monitor*` CLI options and the monitoring web view