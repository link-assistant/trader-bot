---
id: REQ-004
title: The view updates as markets move (not a static snapshot)
status: delivered
kind: feature
priority: must
baseline_commit: 6912b41
last_reviewed: 2026-12-13
depends_on: ['REQ-002', 'REQ-003']
blocks: ['REQ-033']
decisions: ['DEC-003', 'DEC-012']
open_issues: []
---

# REQ-004 — The view updates as markets move (not a static snapshot)

**Status:** ✅ delivered  
**Kind:** feature · **Priority:** must · **Baseline:** `6912b41` · **Last reviewed:** 2026-12-13

## Source

> … which ranges of prices are currently likely.

Source: [issue #14](https://github.com/link-assistant/trader-bot/issues/14) · decomposition: [DEC-012](../decisions.md#dec-012).

## Acceptance criteria

- ✅ **AC-1** — The backend refresh loop advances the price simulation on every cycle.
  - Evidence: [src/monitoring/runner.rs:239-260](https://github.com/link-assistant/trader-bot/blob/6912b41/src/monitoring/runner.rs#L239-L260), [src/main.rs:382-398](https://github.com/link-assistant/trader-bot/blob/6912b41/src/main.rs#L382-L398)
- ✅ **AC-2** — Prediction probabilities are re-fetched/jittered and recorded over time.
  - Evidence: [src/monitoring/runner.rs:406-450](https://github.com/link-assistant/trader-bot/blob/6912b41/src/monitoring/runner.rs#L406-L450)
- ✅ **AC-3** — The frontend polls the API and redraws.
  - Evidence: [web/app.js:16-18](https://github.com/link-assistant/trader-bot/blob/6912b41/web/app.js#L16-L18), [web/app.js:436-497](https://github.com/link-assistant/trader-bot/blob/6912b41/web/app.js#L436-L497)

## Evidence

### Code

- [src/monitoring/runner.rs:239-260](https://github.com/link-assistant/trader-bot/blob/6912b41/src/monitoring/runner.rs#L239-L260)
- [src/monitoring/runner.rs:406-450](https://github.com/link-assistant/trader-bot/blob/6912b41/src/monitoring/runner.rs#L406-L450)
- [web/app.js:16-18](https://github.com/link-assistant/trader-bot/blob/6912b41/web/app.js#L16-L18)

### Tests / verification

- [refresh_once_* tests](https://github.com/link-assistant/trader-bot/blob/6912b41/src/monitoring/runner.rs#L660-L717)

### Documents

- [02 §R1](https://github.com/link-assistant/trader-bot/blob/6912b41/docs/case-studies/issue-14/02-requirements.md#L8-L20)

## Dependencies

- **Depends on:** REQ-002, REQ-003
- **Blocks:** REQ-033

## History

| Date | Change | Decision / reference |
| --- | --- | --- |
| 2026-12-12 | Extracted from R1. | DEC-012 |

## Notes

Polling rather than push for the chart; the page itself also has live WebSocket exchange rows (REQ-017).

