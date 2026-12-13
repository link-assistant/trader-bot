---
id: REQ-005
title: Derive ranges from more than one prediction-market source
status: delivered
kind: feature
priority: must
baseline_commit: 6912b41
last_reviewed: 2026-12-13
depends_on: ['REQ-003', 'REQ-018']
blocks: ['REQ-033']
decisions: ['DEC-002', 'DEC-014', 'DEC-015']
open_issues: ['OI-001', 'OI-007']
---

# REQ-005 — Derive ranges from more than one prediction-market source

**Status:** ✅ delivered  
**Kind:** feature · **Priority:** must · **Baseline:** `6912b41` · **Last reviewed:** 2026-12-13

## Source

> … according to prediction markets … (02 §R1: 'one or more prediction-market venues, not a single source')

Source: [issue #14](https://github.com/link-assistant/trader-bot/issues/14) · decomposition: [DEC-012](../decisions.md#dec-012).

## Acceptance criteria

- ✅ **AC-1** — The provider abstraction can hold multiple venues.
  - Evidence: [src/prediction/aggregate.rs:51-90](https://github.com/link-assistant/trader-bot/blob/fdcf629/src/prediction/aggregate.rs#L51-L90) — `AggregatedPredictionProvider` holds `Vec<Arc<dyn PredictionMarketProvider>>`; trait defaults `venue_ids()`/`discover_markets()` at [src/prediction/provider.rs:76-90](https://github.com/link-assistant/trader-bot/blob/fdcf629/src/prediction/provider.rs#L76-L90)
- ✅ **AC-2** — More than one live venue is implemented and selectable at runtime.
  - Evidence: Manifold + Polymarket venues at [src/main.rs:386-467](https://github.com/link-assistant/trader-bot/blob/caa6cf3/src/main.rs#L386-L467) (`--monitor-venue polymarket|aggregated`); [src/prediction/polymarket.rs:274-362](https://github.com/link-assistant/trader-bot/blob/fdcf629/src/prediction/polymarket.rs#L274-L362)
- ✅ **AC-3** — Probabilities from multiple venues are merged into one range (cross-venue aggregation).
  - Evidence: venue-prefixed id routing and fan-out at [src/prediction/aggregate.rs:137-232](https://github.com/link-assistant/trader-bot/blob/fdcf629/src/prediction/aggregate.rs#L137-L232); merged probabilities flow through the existing `push_prediction` → `build_likelihood_bands` pipeline. Verified live: `--monitor-venue aggregated` on a real Polymarket slug served `venues: ["MANIFOLD","POLYMARKET"]` with Manifold gracefully skipped for an unknown slug.

## Evidence

### Code

- [src/prediction/aggregate.rs:1-272](https://github.com/link-assistant/trader-bot/blob/fdcf629/src/prediction/aggregate.rs#L1-L272)
- [src/prediction/polymarket.rs:1-364](https://github.com/link-assistant/trader-bot/blob/fdcf629/src/prediction/polymarket.rs#L1-L364)
- [src/main.rs:336-469](https://github.com/link-assistant/trader-bot/blob/caa6cf3/src/main.rs#L336-L469)

### Tests / verification

- [aggregate venue tests (fan-out, multi-venue collect, skip-unknown)](https://github.com/link-assistant/trader-bot/blob/fdcf629/src/prediction/aggregate.rs#L273-L418)
- [Polymarket Gamma/Data API fixture tests](https://github.com/link-assistant/trader-bot/blob/fdcf629/src/prediction/polymarket.rs#L365-L570)
- Live smoke: `--monitor-venue polymarket` and `--monitor-venue aggregated` against a real Gamma slug (2026-12-13).

### Documents

- [02 §R1 AC2](https://github.com/link-assistant/trader-bot/blob/6912b41/docs/case-studies/issue-14/02-requirements.md#L14-L19)
- [DEC-014 venue-level reading](../decisions.md#dec-014), [DEC-015](../decisions.md#dec-015)

## Dependencies

- **Depends on:** REQ-003, REQ-018
- **Blocks:** REQ-033

## History

| Date | Change | Decision / reference |
| --- | --- | --- |
| 2026-12-12 | Extracted from R1's 'not a single source'. | DEC-012 |
| 2026-12-13 | Ownership/interpretation unresolved: 'one or more' vs 'not a single source' is internally contradictory. | DEC-014 |
| 2026-12-13 | Delivered: Polymarket second venue + `AggregatedPredictionProvider` fan-out/merge; venue-level reading ratified and implemented. | DEC-014, DEC-015 |

## Notes

The venue-level reading of "not a single source" (DEC-014) is now satisfied by
code: two live venues and a merging aggregator. Kalshi remains unimplemented
(future work); the requirement needs ≥2 venues, which is met.

## Open issues

- [OI-001](../open-issues.md#oi-001) — resolved
- [OI-007](../open-issues.md#oi-007) — resolved

