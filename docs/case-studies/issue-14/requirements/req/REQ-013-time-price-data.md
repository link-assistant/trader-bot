---
id: REQ-013
title: Consume prediction-market data carrying both time and price
status: partial
kind: feature
priority: must
baseline_commit: 6912b41
last_reviewed: 2026-12-13
depends_on: ['REQ-018']
blocks: ['REQ-014', 'REQ-033']
decisions: ['DEC-004', 'DEC-007', 'DEC-012']
open_issues: ['OI-002']
---

# REQ-013 — Consume prediction-market data carrying both time and price

**Status:** ◐ partial  
**Kind:** feature · **Priority:** must · **Baseline:** `6912b41` · **Last reviewed:** 2026-12-13

## Source

> As most prediction market contain data on both time and price …

Source: [issue #14](https://github.com/link-assistant/trader-bot/issues/14) · decomposition: [DEC-012](../decisions.md#dec-012).

## Acceptance criteria

- ✅ **AC-1** — Each prediction snapshot carries a capture time and a strike/oracle price.
  - Evidence: [src/prediction/types.rs:98-130](https://github.com/link-assistant/trader-bot/blob/6912b41/src/prediction/types.rs#L98-L130)
- ✅ **AC-2** — The system stores a time series of snapshots and uses it to build per-time stripe columns.
  - Evidence: [src/monitoring/state.rs:314-347](https://github.com/link-assistant/trader-bot/blob/6912b41/src/monitoring/state.rs#L314-L347), [web/app.js:456-497](https://github.com/link-assistant/trader-bot/blob/6912b41/web/app.js#L456-L497)
- ❌ **AC-3** — Venue-provided price history / buckets / candles are consumed.
  - Evidence: No provider calls a history/candles endpoint; only current probabilities are polled. [src/prediction/manifold.rs:260-289](https://github.com/link-assistant/trader-bot/blob/6912b41/src/prediction/manifold.rs#L260-L289)

## Evidence

### Code

- [src/prediction/types.rs:98-130](https://github.com/link-assistant/trader-bot/blob/6912b41/src/prediction/types.rs#L98-L130)
- [src/monitoring/state.rs:314-347](https://github.com/link-assistant/trader-bot/blob/6912b41/src/monitoring/state.rs#L314-L347)
- [src/prediction/manifold.rs:260-289](https://github.com/link-assistant/trader-bot/blob/6912b41/src/prediction/manifold.rs#L260-L289)

### Tests / verification

- [band_history_records_entries](https://github.com/link-assistant/trader-bot/blob/6912b41/src/monitoring/state.rs#L637-L659)

### Documents

- [02 §R4](https://github.com/link-assistant/trader-bot/blob/6912b41/docs/case-studies/issue-14/02-requirements.md#L48-L59)

## Dependencies

- **Depends on:** REQ-018
- **Blocks:** REQ-014, REQ-033

## History

| Date | Change | Decision / reference |
| --- | --- | --- |
| 2026-12-12 | Extracted from R4. | DEC-012 |
| 2026-12-13 | Acceptance narrowed in practice to locally captured snapshot history; venue history endpoints were not implemented. Tracked as an unresolved interpretation. | DEC-007 |

## Notes

The time series is built by polling, which is a valid interpretation of 'data on both time and price', but it is not the venue's own historical price/likelihood data that the research identified (S4/S5).

## Open issues

- [OI-002](../open-issues.md#oi-002)

