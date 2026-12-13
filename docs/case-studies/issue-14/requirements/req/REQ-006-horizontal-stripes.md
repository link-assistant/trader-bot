---
id: REQ-006
title: Render likely ranges as horizontal stripes
status: delivered
kind: feature
priority: must
baseline_commit: 6912b41
last_reviewed: 2026-12-13
depends_on: ['REQ-003', 'REQ-009']
blocks: ['REQ-007', 'REQ-008', 'REQ-033']
decisions: ['DEC-004', 'DEC-008', 'DEC-012']
open_issues: ['OI-008']
---

# REQ-006 — Render likely ranges as horizontal stripes

**Status:** ✅ delivered  
**Kind:** feature · **Priority:** must · **Baseline:** `6912b41` · **Last reviewed:** 2026-12-13

## Source

> So we should be able to show price ranges in blue horizontal stripes …

Source: [issue #14](https://github.com/link-assistant/trader-bot/issues/14) · decomposition: [DEC-012](../decisions.md#dec-012).

## Acceptance criteria

- ✅ **AC-1** — A heatmap/cell series is used for the stripes.
  - Evidence: [web/app.js:389-409](https://github.com/link-assistant/trader-bot/blob/6912b41/web/app.js#L389-L409)
- ✅ **AC-2** — Cells are densified on the price series' shared time grid so they tile as bands, not vertical ticks.
  - Evidence: [densifyStripes](https://github.com/link-assistant/trader-bot/blob/6912b41/web/app.js#L270-L324), [web/app.js:456-497](https://github.com/link-assistant/trader-bot/blob/6912b41/web/app.js#L456-L497)
- ✅ **AC-3** — Bands cover concrete price intervals.
  - Evidence: [src/prediction/types.rs:434-477](https://github.com/link-assistant/trader-bot/blob/6912b41/src/prediction/types.rs#L434-L477)

## Evidence

### Code

- [web/app.js:389-409](https://github.com/link-assistant/trader-bot/blob/6912b41/web/app.js#L389-L409)
- [web/app.js:270-324](https://github.com/link-assistant/trader-bot/blob/6912b41/web/app.js#L270-L324)
- [src/prediction/types.rs:434-477](https://github.com/link-assistant/trader-bot/blob/6912b41/src/prediction/types.rs#L434-L477)

### Tests / verification

- [canvas + price assertions; no stripe-shape assertion](https://github.com/link-assistant/trader-bot/blob/6912b41/scripts/browser-smoke.mjs#L118-L190)

### Documents

- [02 §R2](https://github.com/link-assistant/trader-bot/blob/6912b41/docs/case-studies/issue-14/02-requirements.md#L21-L32)

## Dependencies

- **Depends on:** REQ-003, REQ-009
- **Blocks:** REQ-007, REQ-008, REQ-033

## History

| Date | Change | Decision / reference |
| --- | --- | --- |
| 2026-12-12 | Extracted from R2. | DEC-012 |
| 2026-12-12 | Rendering changed from sparse per-snapshot cells to a shared resampled grid + densified columns. | DEC-004 |

## Notes

The rendering is present in code and was visually inspected during review, but CI does not assert that stripes exist or are horizontal (only that a canvas exists).

## Open issues

- [OI-008](../open-issues.md#oi-008)

