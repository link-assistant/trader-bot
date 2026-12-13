---
id: REQ-010
title: Continue the trend line as a dashed/dotted projection
status: delivered
kind: feature
priority: must
baseline_commit: 6912b41
last_reviewed: 2026-12-13
depends_on: ['REQ-002', 'REQ-003']
blocks: ['REQ-011', 'REQ-033']
decisions: ['DEC-001', 'DEC-008', 'DEC-012']
open_issues: ['OI-008']
---

# REQ-010 — Continue the trend line as a dashed/dotted projection

**Status:** ✅ delivered  
**Kind:** feature · **Priority:** must · **Baseline:** `6912b41` · **Last reviewed:** 2026-12-13

## Source

> Also we should be able to continue trand line in dashed/dotted graph …

Source: [issue #14](https://github.com/link-assistant/trader-bot/issues/14) · decomposition: [DEC-012](../decisions.md#dec-012).

## Acceptance criteria

- ✅ **AC-1** — A second line series is added with `LineStyle.Dashed`.
  - Evidence: [web/app.js:378-387](https://github.com/link-assistant/trader-bot/blob/6912b41/web/app.js#L378-L387)
- ✅ **AC-2** — The projection is visually distinct from history.
  - Evidence: [web/app.js:378-387](https://github.com/link-assistant/trader-bot/blob/6912b41/web/app.js#L378-L387) (different colour/width, no markers)

## Evidence

### Code

- [web/app.js:378-387](https://github.com/link-assistant/trader-bot/blob/6912b41/web/app.js#L378-L387)
- [web/app.js:499-514](https://github.com/link-assistant/trader-bot/blob/6912b41/web/app.js#L499-L514)

### Tests / verification

- [no projection assertion](https://github.com/link-assistant/trader-bot/blob/6912b41/scripts/browser-smoke.mjs#L118-L190)

### Documents

- [02 §R3](https://github.com/link-assistant/trader-bot/blob/6912b41/docs/case-studies/issue-14/02-requirements.md#L34-L46)

## Dependencies

- **Depends on:** REQ-002, REQ-003
- **Blocks:** REQ-011, REQ-033

## History

| Date | Change | Decision / reference |
| --- | --- | --- |
| 2026-12-12 | Extracted from R3; fixed from `lineType`/`LineType.Dashed` to `lineStyle` after review item 3. | DEC-001 |

## Notes

Delivered; no automated visual assertion.

## Open issues

- [OI-008](../open-issues.md#oi-008)

