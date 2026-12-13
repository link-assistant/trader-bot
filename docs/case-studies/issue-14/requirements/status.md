# Status dashboard

Baseline: `6912b41` (PR #15 head, merged as `e0c3790`) · audited 2026-12-13 ·
gap closures landed in PR #16 (commits `fdcf629`, `caa6cf3`, `c129fcb`,
`8a57c8a`, `ce725fd`).

## Totals

| Kind | ✅ delivered | ◐ partial | ❌ missing | ❓ unverifiable | Total |
| --- | ---: | ---: | ---: | ---: | ---: |
| Feature | 23 | 0 | 0 | 0 | 23 |
| Constraint | 1 | 0 | 0 | 0 | 1 |
| Process | 8 | 0 | 0 | 1 | 9 |
| **All** | **32** | **0** | **0** | **1** | **33** |

Every partial and the one missing requirement from the 2026-12-13 audit are now
delivered with pinned code/test evidence. The single remaining ❓ is
[REQ-032](req/REQ-032-single-session.md) ("single working session"), which
cannot be established from repository artifacts and does not gate completion.

## Delivered (32)

The core visualisation and process deliverables from PR #15:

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
- Bot view: [REQ-020](req/REQ-020-order-status-lifecycle.md),
  [REQ-021](req/REQ-021-fills.md), [REQ-022](req/REQ-022-planned-orders.md)
- Case study and process: [REQ-025](req/REQ-025-collect-issue-data.md),
  [REQ-026](req/REQ-026-deep-case-study.md),
  [REQ-027](req/REQ-027-online-research.md),
  [REQ-029](req/REQ-029-solutions-per-requirement.md),
  [REQ-030](req/REQ-030-library-survey.md),
  [REQ-031](req/REQ-031-single-pr.md)

The nine former partials, closed in PR #16:

| Req | What closed it | Evidence anchor |
| --- | --- | --- |
| [REQ-005](req/REQ-005-multi-venue.md) | Polymarket second venue + `AggregatedPredictionProvider` fan-out/merge | `fdcf629` |
| [REQ-013](req/REQ-013-time-price-data.md) | `market_history` on the provider trait; Polymarket Data API + Manifold oracle series consumed | `fdcf629` |
| [REQ-014](req/REQ-014-min-max-at-time.md) | Time-varying p10/p50/p90 `LineSeries` from `band_history` | `c129fcb` |
| [REQ-017](req/REQ-017-realtime-exchange-data.md) | Chart fed by the live venue stream (`primaryVenue`/`onPrice`) | `c129fcb` |
| [REQ-018](req/REQ-018-worldwide-prediction-markets.md) | Two live venues + `/api/v1/venues` + `VenueBar` selector | `fdcf629`, `c129fcb` |
| [REQ-019](req/REQ-019-bot-monitoring-view.md) | Config-first monitor; `--monitor-account`; configured allocation as target (scoped: exchange simulated — DEC-016) | `caa6cf3`, `ce725fd` |
| [REQ-023](req/REQ-023-wallet-positions-decisions.md) | Strategy decision log (`plan_to_decisions` → `/api/v1/decisions` → panel) | `fdcf629`, `c129fcb` |
| [REQ-024](req/REQ-024-more-monitoring-systems.md) | `docs/monitoring/` Prometheus/Alertmanager/Grafana artifacts | `8a57c8a` |
| [REQ-028](req/REQ-028-list-all-requirements.md) | This 33-requirement register replaces the compound R1–R12 list | `eafc1a6` |

And the former missing requirement:

| Req | What closed it |
| --- | --- |
| [REQ-033](req/REQ-033-everything-done.md) | All partials delivered; PR #16 body states delivery honestly and uses `Closes #14` (DEC-020). |

## Unverifiable (1)

| Req | Why |
| --- | --- |
| [REQ-032](req/REQ-032-single-session.md) | "Single working session" cannot be verified from git/PR data; the review timeline spans multiple rounds. |

## Dependency-critical path

The longest chain to the completion requirement, now fully closed:

```
REQ-018 (venues) → REQ-013 (time+price data) → REQ-014 (min/max at time) → REQ-033 (all done)
REQ-018 (venues) → REQ-005 (multi-venue) ───────────────────────────────→ REQ-033
REQ-019 (bot view) → REQ-023 (wallet/decisions) ────────────────────────→ REQ-033
```

See the full DAG in [dependencies.md](dependencies.md).

## What green CI proves — and does not prove

Green CI on this branch proves:

- the crate builds, lints and tests on three OSes and MSRV 1.85
  (`cargo test --all-features`: 213 + 17 + 1 + 3 passed, clippy clean);
- the page renders a canvas and the latest price is inside the viewport in the
  browser smoke test;
- the demo payload matches its generator byte-for-byte (`--monitor-export`).

It does **not** prove:

- that stripes are horizontal, blue, and opacity-ordered (no pixel assertion —
  [OI-008](open-issues.md#oi-008));
- that the dashed projection points at the most likely band (no assertion);
- that percentile lines and bucket masses agree exactly
  ([OI-010](open-issues.md#oi-010));
- that Kalshi is integrated (it is not; future work).

Those gaps are captured as open issues; none of them gates issue #14.