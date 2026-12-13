---
id: REQ-001
title: Web view for monitoring prices against prediction markets
status: delivered
kind: feature
priority: must
baseline_commit: 6912b41
last_reviewed: 2026-12-13
depends_on: ['REQ-002', 'REQ-003', 'REQ-015', 'REQ-016']
blocks: ['REQ-033']
decisions: ['DEC-001', 'DEC-008', 'DEC-012']
open_issues: []
---

# REQ-001 — Web view for monitoring prices against prediction markets

**Status:** ✅ delivered  
**Kind:** feature · **Priority:** must · **Baseline:** `6912b41` · **Last reviewed:** 2026-12-13

## Source

> We need to add web view for monitoring of prices against prediction markets …

Source: [issue #14](https://github.com/link-assistant/trader-bot/issues/14) · decomposition: [DEC-012](../decisions.md#dec-012).

## Acceptance criteria

- ✅ **AC-1** — A web page renders the price chart together with prediction-market-derived ranges.
  - Evidence: [web/index.html:1-39](https://github.com/link-assistant/trader-bot/blob/6912b41/web/index.html#L1-L39), [web/app.js:348-412](https://github.com/link-assistant/trader-bot/blob/6912b41/web/app.js#L348-L412)
- ✅ **AC-2** — The view is a custom application, not a stock TradingView widget embed.
  - Evidence: [web/app.js:348-412](https://github.com/link-assistant/trader-bot/blob/6912b41/web/app.js#L348-L412)
- ✅ **AC-3** — The view is served by the bot and also works as a static demo.
  - Evidence: [src/monitoring/server.rs:369-380](https://github.com/link-assistant/trader-bot/blob/6912b41/src/monitoring/server.rs#L369-L380)

## Evidence

### Code

- [web/index.html:1-39](https://github.com/link-assistant/trader-bot/blob/6912b41/web/index.html#L1-L39)
- [web/app.js:348-412](https://github.com/link-assistant/trader-bot/blob/6912b41/web/app.js#L348-L412)
- [src/monitoring/server.rs:365-390](https://github.com/link-assistant/trader-bot/blob/6912b41/src/monitoring/server.rs#L365-L390)

### Tests / verification

- [browser-smoke: chart canvas + rendered price assertions](https://github.com/link-assistant/trader-bot/blob/6912b41/scripts/browser-smoke.mjs#L141-L190)
- [demo_overview_route_serves_committed_json](https://github.com/link-assistant/trader-bot/blob/6912b41/src/monitoring/server.rs#L621-L640)

### Documents

- [02 §R1](https://github.com/link-assistant/trader-bot/blob/6912b41/docs/case-studies/issue-14/02-requirements.md#L8-L20)

## Dependencies

- **Depends on:** REQ-002, REQ-003, REQ-015, REQ-016
- **Blocks:** REQ-033

## History

| Date | Change | Decision / reference |
| --- | --- | --- |
| 2026-12-12 | Extracted from the issue body and split from the umbrella R1. | DEC-012 |

## Notes

Delivered as a working slice. The live chart exercises this requirement; the static GitHub Pages demo proves the same rendering path.

