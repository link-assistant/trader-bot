---
id: REQ-014
title: Draw min/max price at time as a line or band overlay
status: partial
kind: feature
priority: must
baseline_commit: 6912b41
last_reviewed: 2026-12-13
depends_on: ['REQ-013']
blocks: ['REQ-033']
decisions: ['DEC-007', 'DEC-012']
open_issues: ['OI-002', 'OI-010']
---

# REQ-014 — Draw min/max price at time as a line or band overlay

**Status:** ◐ partial  
**Kind:** feature · **Priority:** must · **Baseline:** `6912b41` · **Last reviewed:** 2026-12-13

## Source

> … what may allow us to draw line or likely range (min/max price at time) on the trading view graph.

Source: [issue #14](https://github.com/link-assistant/trader-bot/issues/14) · decomposition: [DEC-012](../decisions.md#dec-012).

## Acceptance criteria

- ◐ **AC-1** — Per-timestamp min/max (or p10/p90) is derived from prediction-market data.
  - Evidence: Only the current distribution's p10/p90 is derived ([src/prediction/types.rs:367-372](https://github.com/link-assistant/trader-bot/blob/6912b41/src/prediction/types.rs#L367-L372)); no per-time series exists in the payload ([web/data/overview.json](https://github.com/link-assistant/trader-bot/blob/6912b41/web/data/overview.json#L1-L1)).
- ✅ **AC-2** — The overlay is drawn as a line or band on the chart.
  - Evidence: [web/app.js:554-583](https://github.com/link-assistant/trader-bot/blob/6912b41/web/app.js#L554-L583)
- ❌ **AC-3** — The overlay changes with time rather than being a constant horizontal price line.
  - Evidence: [web/app.js:554-583](https://github.com/link-assistant/trader-bot/blob/6912b41/web/app.js#L554-L583) uses `createPriceLine`, i.e. a horizontal line across the whole time axis

## Evidence

### Code

- [src/prediction/types.rs:310-383](https://github.com/link-assistant/trader-bot/blob/6912b41/src/prediction/types.rs#L310-L383)
- [web/app.js:554-583](https://github.com/link-assistant/trader-bot/blob/6912b41/web/app.js#L554-L583)

### Tests / verification

- [range_distribution_percentiles_bracket_the_strikes](https://github.com/link-assistant/trader-bot/blob/6912b41/src/prediction/types.rs#L611-L628)

### Documents

- [02 §R4](https://github.com/link-assistant/trader-bot/blob/6912b41/docs/case-studies/issue-14/02-requirements.md#L48-L59)
- [04 §S4](https://github.com/link-assistant/trader-bot/blob/6912b41/docs/case-studies/issue-14/04-solutions.md#L60-L90)

## Dependencies

- **Depends on:** REQ-013
- **Blocks:** REQ-033

## History

| Date | Change | Decision / reference |
| --- | --- | --- |
| 2026-12-12 | Extracted from R4 as 'min/max price at time'. | DEC-012 |
| 2026-12-13 | Implementation reduced the overlay to current p10/p90 horizontal price lines. This interpretation was not ratified in the docs; recorded as a contradiction. | DEC-007 |

## Notes

This is the clearest partial delivery: the PR text and 05-implementation-plan say 'R4 delivered', while the acceptance criterion asks for a per-time band. A time-varying p10/p90 series built from `band_history` (or venue history) would close it.

## Open issues

- [OI-002](../open-issues.md#oi-002)
- [OI-010](../open-issues.md#oi-010)

