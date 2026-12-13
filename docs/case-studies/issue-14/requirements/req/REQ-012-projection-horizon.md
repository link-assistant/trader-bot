---
id: REQ-012
title: The projection honors the prediction market's time frame
status: delivered
kind: feature
priority: must
baseline_commit: 6912b41
last_reviewed: 2026-12-13
depends_on: ['REQ-003']
blocks: ['REQ-033']
decisions: ['DEC-004', 'DEC-012']
open_issues: []
---

# REQ-012 — The projection honors the prediction market's time frame

**Status:** ✅ delivered  
**Kind:** feature · **Priority:** must · **Baseline:** `6912b41` · **Last reviewed:** 2026-12-13

## Source

> … in accordance with also price range vs time frame.

Source: [issue #14](https://github.com/link-assistant/trader-bot/issues/14) · decomposition: [DEC-012](../decisions.md#dec-012).

## Acceptance criteria

- ✅ **AC-1** — The horizon is derived from the latest market `close_time`.
  - Evidence: [web/app.js:448-454](https://github.com/link-assistant/trader-bot/blob/6912b41/web/app.js#L448-L454)
- ✅ **AC-2** — Stripes and the dashed projection extend to that horizon.
  - Evidence: [web/app.js:456-497](https://github.com/link-assistant/trader-bot/blob/6912b41/web/app.js#L456-L497), [web/app.js:499-514](https://github.com/link-assistant/trader-bot/blob/6912b41/web/app.js#L499-L514)

## Evidence

### Code

- [web/app.js:448-454](https://github.com/link-assistant/trader-bot/blob/6912b41/web/app.js#L448-L454)
- [web/app.js:499-514](https://github.com/link-assistant/trader-bot/blob/6912b41/web/app.js#L499-L514)

### Tests / verification

- [viewport assertion implies horizon fitting](https://github.com/link-assistant/trader-bot/blob/6912b41/scripts/browser-smoke.mjs#L141-L190)

### Documents

- [02 §R3](https://github.com/link-assistant/trader-bot/blob/6912b41/docs/case-studies/issue-14/02-requirements.md#L34-L46)

## Dependencies

- **Depends on:** REQ-003
- **Blocks:** REQ-033

## History

| Date | Change | Decision / reference |
| --- | --- | --- |
| 2026-12-12 | Extracted from R3. | DEC-012 |
| 2026-12-12 | Replaced the fixed 300 s projection with the max market `close_time` after review item 3. | DEC-004 |

## Notes

Delivered.

