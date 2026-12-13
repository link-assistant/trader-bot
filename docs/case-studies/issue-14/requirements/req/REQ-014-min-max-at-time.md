---
id: REQ-014
title: Draw min/max price at time as a line or band overlay
status: delivered
kind: feature
priority: must
baseline_commit: 6912b41
last_reviewed: 2026-12-13
depends_on: ['REQ-013']
blocks: ['REQ-033']
decisions: ['DEC-007', 'DEC-018', 'DEC-012']
open_issues: ['OI-002', 'OI-010']
---

# REQ-014 — Draw min/max price at time as a line or band overlay

**Status:** ✅ delivered  
**Kind:** feature · **Priority:** must · **Baseline:** `6912b41` · **Last reviewed:** 2026-12-13

## Source

> … what may allow us to draw line or likely range (min/max price at time) on the trading view graph.

Source: [issue #14](https://github.com/link-assistant/trader-bot/issues/14) · decomposition: [DEC-012](../decisions.md#dec-012).

## Acceptance criteria

- ✅ **AC-1** — Per-timestamp min/max (or p10/p90) is derived from prediction-market data.
  - Evidence: `quantileFromBands` derives per-timestamp percentiles from each band-history entry at [web/app.js:187-200](https://github.com/link-assistant/trader-bot/blob/c129fcb/web/app.js#L187-L200); the update walks `band_history` keyed by `captured_at` at [web/app.js:608-625](https://github.com/link-assistant/trader-bot/blob/c129fcb/web/app.js#L608-L625)
- ✅ **AC-2** — The overlay is drawn as a line or band on the chart.
  - Evidence: three persistent `LineSeries` (p10/p50/p90) at [web/app.js:438-465](https://github.com/link-assistant/trader-bot/blob/c129fcb/web/app.js#L438-L465)
- ✅ **AC-3** — The overlay changes with time rather than being a constant horizontal price line.
  - Evidence: the horizontal `createPriceLine` p10/p90 lines were replaced; each band-history timestamp contributes one point per percentile line, so the overlay moves as predictions evolve ([web/app.js:608-625](https://github.com/link-assistant/trader-bot/blob/c129fcb/web/app.js#L608-L625)). Venue-provided history additionally feeds `/api/v1/venue-history` (REQ-013).

## Evidence

### Code

- [web/app.js:187-200 (`quantileFromBands`)](https://github.com/link-assistant/trader-bot/blob/c129fcb/web/app.js#L187-L200)
- [web/app.js:438-465 (p10/p50/p90 `LineSeries`)](https://github.com/link-assistant/trader-bot/blob/c129fcb/web/app.js#L438-L465)
- [web/app.js:608-625 (per-timestamp overlay update)](https://github.com/link-assistant/trader-bot/blob/c129fcb/web/app.js#L608-L625)

### Tests / verification

- [range_distribution_percentiles_bracket_the_strikes](https://github.com/link-assistant/trader-bot/blob/6912b41/src/prediction/types.rs#L611-L628)
- Browser smoke (`scripts/browser-smoke.mjs`) renders the chart with the overlay series from the committed demo payload.

### Documents

- [02 §R4](https://github.com/link-assistant/trader-bot/blob/6912b41/docs/case-studies/issue-14/02-requirements.md#L48-L59)
- [04 §S4](https://github.com/link-assistant/trader-bot/blob/6912b41/docs/case-studies/issue-14/04-solutions.md#L60-L90)
- [DEC-018 (supersedes DEC-007)](../decisions.md#dec-018)

## Dependencies

- **Depends on:** REQ-013
- **Blocks:** REQ-033

## History

| Date | Change | Decision / reference |
| --- | --- | --- |
| 2026-12-12 | Extracted from R4 as 'min/max price at time'. | DEC-012 |
| 2026-12-13 | Implementation reduced the overlay to current p10/p90 horizontal price lines. This interpretation was not ratified in the docs; recorded as a contradiction. | DEC-007 |
| 2026-12-13 | Delivered: horizontal price lines replaced by per-timestamp p10/p50/p90 `LineSeries` built from `band_history`; DEC-018 ratifies the time-varying interpretation. | DEC-018 |

## Notes

The literal "at time" clause is now met: the overlay is a time-varying band, not
a constant horizontal line. OI-010 (percentile-vs-bucket consistency) remains
open as a data-quality note and does not gate this requirement.

## Open issues

- [OI-002](../open-issues.md#oi-002) — resolved
- [OI-010](../open-issues.md#oi-010) — open (data-quality note)

