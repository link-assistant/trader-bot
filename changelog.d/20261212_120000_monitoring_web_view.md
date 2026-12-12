---
bump: minor
---

### Added
- Monitoring web view for exchange prices vs prediction markets (issue #14)
  - `prediction` module with `PredictionMarketProvider` trait, a live Manifold
    provider, and a simulated provider for demos and tests
  - Likelihood band computation that converts prediction-market snapshots into
    price-range bands with probability-weighted likelihoods
  - `monitoring` module with an axum JSON API (`/api/v1/overview`, `/prices`,
    `/history`, `/predictions`, `/bands`, `/band-history`, `/orders`, `/health`)
    and an embedded React + Lightweight Charts frontend served from `web/`
  - Chart view renders price ranges as blue horizontal stripes whose opacity
    reflects likelihood, a dashed trend-line continuation toward the most likely
    stripe, and 24h high/low price overlays
  - Bot monitoring panel showing planned orders with buy/sell totals
  - `--monitor` CLI mode (with `--monitor-bind`, `--monitor-port`,
    `--monitor-interval`) that runs the web view with simulated data
- Case study documentation for issue #14 in `docs/case-studies/issue-14/`