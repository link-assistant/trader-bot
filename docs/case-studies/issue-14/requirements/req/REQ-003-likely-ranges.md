---
id: REQ-003
title: Derive likely price ranges from prediction markets
status: delivered
kind: feature
priority: must
baseline_commit: 6912b41
last_reviewed: 2026-12-13
depends_on: ['REQ-018']
blocks: ['REQ-001', 'REQ-004', 'REQ-005', 'REQ-006', 'REQ-009', 'REQ-010', 'REQ-011', 'REQ-012', 'REQ-033']
decisions: ['DEC-002', 'DEC-004', 'DEC-012']
open_issues: ['OI-001']
---

# REQ-003 — Derive likely price ranges from prediction markets

**Status:** ✅ delivered  
**Kind:** feature · **Priority:** must · **Baseline:** `6912b41` · **Last reviewed:** 2026-12-13

## Source

> … we should be able to see according to prediction markets which ranges of prices are currently likely.

Source: [issue #14](https://github.com/link-assistant/trader-bot/issues/14) · decomposition: [DEC-012](../decisions.md#dec-012).

## Acceptance criteria

- ✅ **AC-1** — At least one prediction-market source is queried and converted into a price distribution.
  - Evidence: [src/main.rs:333-374](https://github.com/link-assistant/trader-bot/blob/6912b41/src/main.rs#L333-L374)
- ✅ **AC-2** — The distribution is bucketed into concrete price ranges with likelihood mass.
  - Evidence: [src/prediction/types.rs:310-383](https://github.com/link-assistant/trader-bot/blob/6912b41/src/prediction/types.rs#L310-L383)
- ✅ **AC-3** — The ranges are exposed to the frontend and drawn on the chart.
  - Evidence: [src/monitoring/server.rs:274-300](https://github.com/link-assistant/trader-bot/blob/6912b41/src/monitoring/server.rs#L274-L300), [web/app.js:456-497](https://github.com/link-assistant/trader-bot/blob/6912b41/web/app.js#L456-L497)

## Evidence

### Code

- [src/prediction/types.rs:200-390](https://github.com/link-assistant/trader-bot/blob/6912b41/src/prediction/types.rs#L200-L390)
- [src/monitoring/runner.rs:472-489](https://github.com/link-assistant/trader-bot/blob/6912b41/src/monitoring/runner.rs#L472-L489)
- [web/app.js:456-497](https://github.com/link-assistant/trader-bot/blob/6912b41/web/app.js#L456-L497)

### Tests / verification

- [binary_markets_contribute_to_range_distribution](https://github.com/link-assistant/trader-bot/blob/6912b41/src/prediction/types.rs#L534-L567)
- [range_distribution_percentiles_bracket_the_strikes](https://github.com/link-assistant/trader-bot/blob/6912b41/src/prediction/types.rs#L611-L628)
- [refresh_once_derives_bands_and_ranges](https://github.com/link-assistant/trader-bot/blob/6912b41/src/monitoring/runner.rs#L689-L717)

### Documents

- [02 §R1](https://github.com/link-assistant/trader-bot/blob/6912b41/docs/case-studies/issue-14/02-requirements.md#L8-L20)
- [04 §S1](https://github.com/link-assistant/trader-bot/blob/6912b41/docs/case-studies/issue-14/04-solutions.md#L20-L60)

## Dependencies

- **Depends on:** REQ-018
- **Blocks:** REQ-001, REQ-004, REQ-005, REQ-006, REQ-009, REQ-010, REQ-011, REQ-012, REQ-033

## History

| Date | Change | Decision / reference |
| --- | --- | --- |
| 2026-12-12 | Extracted from R1. First implementation used price-window `LikelihoodBand`s. | DEC-012 |
| 2026-12-12 | Superseded the price-window model with a strike-survival `RangeDistribution` (case-study S1) after review item 7. | DEC-004 |

## Notes

The range math is delivered. The requirement's plural 'prediction markets' is only satisfied per-run if multiple markets from the same venue count; see OI-001.

## Open issues

- [OI-001](../open-issues.md#oi-001)

