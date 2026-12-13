# Status dashboard

Baseline: `6912b41` (PR #15 head, merged as `e0c3790`) · reviewed 2026-12-13.

## Totals

| Kind | ✅ delivered | ◐ partial | ❌ missing | ❓ unverifiable | Total |
| --- | ---: | ---: | ---: | ---: | ---: |
| Feature | 15 | 8 | 0 | 0 | 23 |
| Constraint | 1 | 0 | 0 | 0 | 1 |
| Process | 6 | 1 | 1 | 1 | 9 |
| **All** | **22** | **9** | **1** | **1** | **33** |

This is **not** a "fully delivered" result. The PR description and
`../05-implementation-plan.md` claim R1–R6 delivered; the atomic review shows
eight feature requirements still partial.

## Delivered (22)

The core visualisation and process deliverables are genuinely there:

- View and chart: [REQ-001](req/REQ-001-web-view.md),
  [REQ-002](req/REQ-002-current-price.md),
  [REQ-015](req/REQ-015-custom-tradingview-view.md),
  [REQ-016](req/REQ-016-react.md)
- Data and live behaviour: [REQ-003](req/REQ-003-likely-ranges.md),
  [REQ-004](req/REQ-004-live-updates.md),
  [REQ-009](req/REQ-009-concrete-intervals.md)
- Stripes and projection: [REQ-006](req/REQ-006-horizontal-stripes.md),
  [REQ-007](req/REQ-007-blue-stripes.md),
  [REQ-008](req/REQ-008-opacity-likelihood.md),
  [REQ-010](req/REQ-010-dashed-continuation.md),
  [REQ-011](req/REQ-011-projection-direction.md),
  [REQ-012](req/REQ-012-projection-horizon.md)
- Bot view (simulated): [REQ-020](req/REQ-020-order-status-lifecycle.md),
  [REQ-021](req/REQ-021-fills.md), [REQ-022](req/REQ-022-planned-orders.md)
- Case study and process: [REQ-025](req/REQ-025-collect-issue-data.md),
  [REQ-026](req/REQ-026-deep-case-study.md),
  [REQ-027](req/REQ-027-online-research.md),
  [REQ-029](req/REQ-029-solutions-per-requirement.md),
  [REQ-030](req/REQ-030-library-survey.md),
  [REQ-031](req/REQ-031-single-pr.md)

## Partial (9)

| Req | Missing part | Why it matters | Close by |
| --- | --- | --- | --- |
| [REQ-005](req/REQ-005-multi-venue.md) | Only one live prediction venue runs; no cross-venue aggregation. | R1 says "not a single source"; R5 says "venues worldwide". | Implement a second venue (Polymarket or Kalshi) + an aggregator. |
| [REQ-013](req/REQ-013-time-price-data.md) | Uses locally polled snapshots, not venue-provided price history/buckets/candles. | R4 explicitly points at prediction-market time+price data. | Add a history/candles endpoint to the provider trait and consume it. |
| [REQ-014](req/REQ-014-min-max-at-time.md) | Overlay is a current p10/p90 **horizontal** price line, not a per-time min/max band. | The clause is literally "min/max price **at time**". This is the clearest overstatement. | Build a time series from `band_history`/venue history and draw two line series or a band. |
| [REQ-017](req/REQ-017-realtime-exchange-data.md) | Browser WebSockets feed a side panel, not the chart; the chart polls REST every 5 s. | R5 asks the custom view to use real-time exchange data. | Feed the newest stream tick into the chart series (or state that the panel satisfies the clause). |
| [REQ-018](req/REQ-018-worldwide-prediction-markets.md) | Only Manifold is live; Polymarket/Kalshi are planned. | "Prediction markets across the world" is plural and multi-venue. | Implement one more venue and expose a venue selector. |
| [REQ-019](req/REQ-019-bot-monitoring-view.md) | Monitors a private simulated `monitor_account`, not the bot's configured accounts. | The issue says "our trading bot solution". | Run the monitor over the user's configured accounts/exchange, or document the demo limitation and get sign-off. |
| [REQ-023](req/REQ-023-wallet-positions-decisions.md) | Wallet/positions/account grouping exist; strategy decisions do not. | "and so on" was fixed in the case study to include strategy decisions. | Add a decisions/reason feed and a panel, or remove the claim from acceptance. |
| [REQ-024](req/REQ-024-more-monitoring-systems.md) | `/health`, `/metrics`, health panel delivered; Grafana/Alertmanager dashboards are planned. | This is an explicit issue-title requirement that was missing from R1–R12. | Add `docs/monitoring/` dashboards + alert rules, or descope with the author. |
| [REQ-028](req/REQ-028-list-all-requirements.md) | The list is not "each and all": the title clause is absent and many items are compound. | Process requirement R10 is therefore not fully met. | This register is the replacement; keep `02-requirements.md` as a summary. |

## Missing (1)

| Req | Why | What unblocks it |
| --- | --- | --- |
| [REQ-033](req/REQ-033-everything-done.md) | The umbrella "everything is totally done" claim is false while nine partials remain. | Close the partials (or explicitly descope them with the issue author) and then close issue #14. |

## Unverifiable (1)

| Req | Why |
| --- | --- |
| [REQ-032](req/REQ-032-single-session.md) | "Single working session" cannot be verified from git/PR data; the review timeline spans multiple rounds. |

## Dependency-critical path

The longest chain to the completion requirement is:

```
REQ-018 (venues) → REQ-013 (time+price data) → REQ-014 (min/max at time) → REQ-033 (all done)
REQ-018 (venues) → REQ-005 (multi-venue) ───────────────────────────────→ REQ-033
REQ-019 (bot view) → REQ-023 (wallet/decisions) ────────────────────────→ REQ-033
```

Closing [REQ-018](req/REQ-018-worldwide-prediction-markets.md) unblocks three
other partials (5, 13, 14), so it is the highest-leverage next step. See the
full DAG in [dependencies.md](dependencies.md).

## What green CI proves — and does not prove

Green CI at `6912b41` proves:

- the crate builds, lints and tests on three OSes and MSRV 1.85;
- the page renders a canvas and the latest price is inside the viewport in the
  browser smoke test;
- the demo payload matches its generator byte-for-byte.

It does **not** prove:

- that stripes are horizontal, blue, and opacity-ordered (no pixel assertion);
- that the dashed projection points at the most likely band (no assertion);
- that min/max overlays vary with time (they do not);
- that more than one prediction venue is used (it is not);
- that the chart uses the WebSocket feed (it does not).

Those gaps are captured as [OI-008](open-issues.md#oi-008) and
[OI-003](open-issues.md#oi-003).
