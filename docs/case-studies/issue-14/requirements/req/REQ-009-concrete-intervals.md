---
id: REQ-009
title: Stripes map to concrete price intervals from market outcomes/buckets
status: delivered
kind: feature
priority: must
baseline_commit: 6912b41
last_reviewed: 2026-12-13
depends_on: ['REQ-003']
blocks: ['REQ-006', 'REQ-033']
decisions: ['DEC-004', 'DEC-012']
open_issues: []
---

# REQ-009 — Stripes map to concrete price intervals from market outcomes/buckets

**Status:** ✅ delivered  
**Kind:** feature · **Priority:** must · **Baseline:** `6912b41` · **Last reviewed:** 2026-12-13

## Source

> … price ranges … (02 §R2 AC3: concrete intervals such as $95k–$100k)

Source: [issue #14](https://github.com/link-assistant/trader-bot/issues/14) · decomposition: [DEC-012](../decisions.md#dec-012).

## Acceptance criteria

- ✅ **AC-1** — Range buckets have numeric low/high edges.
  - Evidence: [src/prediction/types.rs:125-150](https://github.com/link-assistant/trader-bot/blob/6912b41/src/prediction/types.rs#L125-L150), [src/prediction/types.rs:310-383](https://github.com/link-assistant/trader-bot/blob/6912b41/src/prediction/types.rs#L310-L383)
- ✅ **AC-2** — The frontend draws cells using those edges.
  - Evidence: [web/app.js:186-324](https://github.com/link-assistant/trader-bot/blob/6912b41/web/app.js#L186-L324)

## Evidence

### Code

- [src/prediction/types.rs:125-150](https://github.com/link-assistant/trader-bot/blob/6912b41/src/prediction/types.rs#L125-L150)
- [src/prediction/types.rs:310-383](https://github.com/link-assistant/trader-bot/blob/6912b41/src/prediction/types.rs#L310-L383)
- [web/app.js:186-324](https://github.com/link-assistant/trader-bot/blob/6912b41/web/app.js#L186-L324)

### Tests / verification

- [binary_markets_contribute_to_range_distribution](https://github.com/link-assistant/trader-bot/blob/6912b41/src/prediction/types.rs#L534-L567)

### Documents

- [02 §R2](https://github.com/link-assistant/trader-bot/blob/6912b41/docs/case-studies/issue-14/02-requirements.md#L21-L32)

## Dependencies

- **Depends on:** REQ-003
- **Blocks:** REQ-006, REQ-033

## History

| Date | Change | Decision / reference |
| --- | --- | --- |
| 2026-12-12 | Extracted from R2. | DEC-012 |

## Notes

Delivered through `RangeBucket`/`RangeDistribution`; the heatmap resamples to a shared 40-bucket grid for uniform geometry.

