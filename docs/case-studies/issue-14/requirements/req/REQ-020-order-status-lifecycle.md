---
id: REQ-020
title: Show orders placed and their status lifecycle
status: delivered
kind: feature
priority: must
baseline_commit: 6912b41
last_reviewed: 2026-12-13
depends_on: ['REQ-019']
blocks: ['REQ-021', 'REQ-033']
decisions: ['DEC-005', 'DEC-012']
open_issues: ['OI-005']
---

# REQ-020 — Show orders placed and their status lifecycle

**Status:** ✅ delivered  
**Kind:** feature · **Priority:** must · **Baseline:** `6912b41` · **Last reviewed:** 2026-12-13

## Source

> … so we can see how it trades …

Source: [issue #14](https://github.com/link-assistant/trader-bot/issues/14) · decomposition: [DEC-012](../decisions.md#dec-012).

## Acceptance criteria

- ✅ **AC-1** — Placed orders are serialized with status/fill fields.
  - Evidence: [src/monitoring/state.rs:160-230](https://github.com/link-assistant/trader-bot/blob/6912b41/src/monitoring/state.rs#L160-L230), [src/monitoring/runner.rs:543-567](https://github.com/link-assistant/trader-bot/blob/6912b41/src/monitoring/runner.rs#L543-L567)
- ✅ **AC-2** — The UI renders the status lifecycle.
  - Evidence: [web/app.js:702-746](https://github.com/link-assistant/trader-bot/blob/6912b41/web/app.js#L702-L746)

## Evidence

### Code

- [src/monitoring/state.rs:160-230](https://github.com/link-assistant/trader-bot/blob/6912b41/src/monitoring/state.rs#L160-L230)
- [web/app.js:702-746](https://github.com/link-assistant/trader-bot/blob/6912b41/web/app.js#L702-L746)

### Tests / verification

- [trading test asserts placed orders and fills](https://github.com/link-assistant/trader-bot/blob/6912b41/src/monitoring/runner.rs#L718-L783)

### Documents

- [02 §R6](https://github.com/link-assistant/trader-bot/blob/6912b41/docs/case-studies/issue-14/02-requirements.md#L73-L87)

## Dependencies

- **Depends on:** REQ-019
- **Blocks:** REQ-021, REQ-033

## History

| Date | Change | Decision / reference |
| --- | --- | --- |
| 2026-12-12 | Extracted from R6. | DEC-012 |

## Notes

Delivered for the simulated exchange; the status values come from the simulator.

## Open issues

- [OI-005](../open-issues.md#oi-005)

