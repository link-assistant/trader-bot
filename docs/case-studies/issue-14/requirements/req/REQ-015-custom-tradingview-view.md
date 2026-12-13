---
id: REQ-015
title: Build a custom view on a TradingView chart component
status: delivered
kind: feature
priority: must
baseline_commit: 6912b41
last_reviewed: 2026-12-13
depends_on: []
blocks: ['REQ-001', 'REQ-019', 'REQ-033']
decisions: ['DEC-001', 'DEC-008', 'DEC-012']
open_issues: []
---

# REQ-015 — Build a custom view on a TradingView chart component

**Status:** ✅ delivered  
**Kind:** feature · **Priority:** must · **Baseline:** `6912b41` · **Last reviewed:** 2026-12-13

## Source

> So we developing custom view for trading view graph … / All done on top of tradingview component …

Source: [issue #14](https://github.com/link-assistant/trader-bot/issues/14) · decomposition: [DEC-012](../decisions.md#dec-012).

## Acceptance criteria

- ✅ **AC-1** — The chart uses a TradingView-authored library (Lightweight Charts), not an embedded widget.
  - Evidence: [web/index.html:22-33](https://github.com/link-assistant/trader-bot/blob/6912b41/web/index.html#L22-L33), [web/app.js:1-9](https://github.com/link-assistant/trader-bot/blob/6912b41/web/app.js#L1-L9)
- ✅ **AC-2** — Custom series/overlays are added on top of it.
  - Evidence: [web/app.js:380-409](https://github.com/link-assistant/trader-bot/blob/6912b41/web/app.js#L380-L409)

## Evidence

### Code

- [web/index.html:22-33](https://github.com/link-assistant/trader-bot/blob/6912b41/web/index.html#L22-L33)
- [web/app.js:1-9](https://github.com/link-assistant/trader-bot/blob/6912b41/web/app.js#L1-L9)

### Tests / verification

- [canvas renders](https://github.com/link-assistant/trader-bot/blob/6912b41/scripts/browser-smoke.mjs#L118-L190)

### Documents

- [02 §R7](https://github.com/link-assistant/trader-bot/blob/6912b41/docs/case-studies/issue-14/02-requirements.md#L88-L96)
- [04 §S7 survey](https://github.com/link-assistant/trader-bot/blob/6912b41/docs/case-studies/issue-14/04-solutions.md#L220-L260)

## Dependencies

- **Depends on:** —
- **Blocks:** REQ-001, REQ-019, REQ-033

## History

| Date | Change | Decision / reference |
| --- | --- | --- |
| 2026-12-12 | Extracted from R5/R7; Lightweight Charts chosen over Advanced Charts. | DEC-001 |

## Notes

Delivered. Lightweight Charts is the open-source TradingView chart component; the commercial Advanced Charts library was explicitly rejected.

