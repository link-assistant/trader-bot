---
id: REQ-018
title: Use prediction-market data from multiple venues worldwide
status: delivered
kind: feature
priority: must
baseline_commit: 6912b41
last_reviewed: 2026-12-13
depends_on: []
blocks: ['REQ-003', 'REQ-005', 'REQ-013', 'REQ-024', 'REQ-033']
decisions: ['DEC-002', 'DEC-014', 'DEC-015', 'DEC-012']
open_issues: ['OI-001', 'OI-007']
---

# REQ-018 — Use prediction-market data from multiple venues worldwide

**Status:** ✅ delivered  
**Kind:** feature · **Priority:** must · **Baseline:** `6912b41` · **Last reviewed:** 2026-12-13

## Source

> … + prediction markets across the world.

Source: [issue #14](https://github.com/link-assistant/trader-bot/issues/14) · decomposition: [DEC-012](../decisions.md#dec-012).

## Acceptance criteria

- ✅ **AC-1** — At least one live prediction venue is integrated.
  - Evidence: [src/prediction/manifold.rs:1-80](https://github.com/link-assistant/trader-bot/blob/6912b41/src/prediction/manifold.rs#L1-L80), venue arms in [src/main.rs:386-467](https://github.com/link-assistant/trader-bot/blob/caa6cf3/src/main.rs#L386-L467)
- ✅ **AC-2** — Multiple venues (e.g. Polymarket, Kalshi, Manifold, PredictIt) are integrated/aggregated.
  - Evidence: Manifold + Polymarket are live and `AggregatedPredictionProvider` fans out and merges them: [src/prediction/polymarket.rs:1-199](https://github.com/link-assistant/trader-bot/blob/fdcf629/src/prediction/polymarket.rs#L1-L199), [src/prediction/aggregate.rs:51-90](https://github.com/link-assistant/trader-bot/blob/fdcf629/src/prediction/aggregate.rs#L51-L90); `--monitor-venue aggregated` runs both (DEC-015). Kalshi remains unimplemented (future work).
- ✅ **AC-3** — Geographic/venue diversity is visible in the UI.
  - Evidence: venue selector `VenueBar` at [web/app.js:670-692](https://github.com/link-assistant/trader-bot/blob/c129fcb/web/app.js#L670-L692), venue filtering at [web/app.js:697-708](https://github.com/link-assistant/trader-bot/blob/c129fcb/web/app.js#L697-L708); venues exposed via `GET /api/v1/venues` at [src/monitoring/server.rs:320-324](https://github.com/link-assistant/trader-bot/blob/fdcf629/src/monitoring/server.rs#L320-L324); snapshots carry `provider` provenance ([src/prediction/types.rs:123](https://github.com/link-assistant/trader-bot/blob/fdcf629/src/prediction/types.rs#L123)).

## Evidence

### Code

- [src/prediction/polymarket.rs:1-570](https://github.com/link-assistant/trader-bot/blob/fdcf629/src/prediction/polymarket.rs#L1-L570)
- [src/prediction/aggregate.rs:1-418](https://github.com/link-assistant/trader-bot/blob/fdcf629/src/prediction/aggregate.rs#L1-L418)
- [src/main.rs:336-467](https://github.com/link-assistant/trader-bot/blob/caa6cf3/src/main.rs#L336-L467)
- [web/app.js:670-708 (`VenueBar` + `filterByVenue`)](https://github.com/link-assistant/trader-bot/blob/c129fcb/web/app.js#L670-L708)

### Tests / verification

- [Manifold provider fixture tests](https://github.com/link-assistant/trader-bot/blob/fdcf629/src/prediction/manifold.rs#L384-L639)
- [Polymarket Gamma/Data API fixture tests](https://github.com/link-assistant/trader-bot/blob/fdcf629/src/prediction/polymarket.rs#L365-L570)
- [aggregate multi-venue tests](https://github.com/link-assistant/trader-bot/blob/fdcf629/src/prediction/aggregate.rs#L273-L418)
- Live smoke: `--monitor-venue aggregated` served `venues: ["MANIFOLD","POLYMARKET"]` (2026-12-13).

### Documents

- [02 §R5](https://github.com/link-assistant/trader-bot/blob/6912b41/docs/case-studies/issue-14/02-requirements.md#L61-L72)
- [03 venue research](https://github.com/link-assistant/trader-bot/blob/6912b41/docs/case-studies/issue-14/03-research.md#L60-L160)
- [DEC-014 (venue-level reading, ratified)](../decisions.md#dec-014), [DEC-015](../decisions.md#dec-015)

## Dependencies

- **Depends on:** —
- **Blocks:** REQ-003, REQ-005, REQ-013, REQ-024, REQ-033

## History

| Date | Change | Decision / reference |
| --- | --- | --- |
| 2026-12-12 | Extracted from R5. | DEC-012 |
| 2026-12-12 | Manifold chosen as the first (and only) live venue; Polymarket/Kalshi deferred. | DEC-002 |
| 2026-12-13 | Delivered: Polymarket second live venue, `AggregatedPredictionProvider` merge, `/api/v1/venues` + `VenueBar` UI; DEC-002 superseded. | DEC-014, DEC-015 |

## Notes

Two live venues (Manifold, Polymarket) plus a merging aggregator satisfy the
venue-level reading of "across the world". Kalshi and PredictIt remain
unimplemented; the provider trait and aggregator make adding them a
single-provider change.

## Open issues

- [OI-001](../open-issues.md#oi-001) — resolved
- [OI-007](../open-issues.md#oi-007) — resolved

