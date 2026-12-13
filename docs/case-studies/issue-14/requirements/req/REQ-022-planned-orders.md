---
id: REQ-022
title: Show orders planned before they are placed
status: delivered
kind: feature
priority: must
baseline_commit: 6912b41
last_reviewed: 2026-12-13
depends_on: ['REQ-019']
blocks: ['REQ-033']
decisions: ['DEC-005', 'DEC-012']
open_issues: []
---

# REQ-022 — Show orders planned before they are placed

**Status:** ✅ delivered  
**Kind:** feature · **Priority:** must · **Baseline:** `6912b41` · **Last reviewed:** 2026-12-13

## Source

> … which orders are planned to be placed and so on.

Source: [issue #14](https://github.com/link-assistant/trader-bot/issues/14) · decomposition: [DEC-012](../decisions.md#dec-012).

## Acceptance criteria

- ✅ **AC-1** — A dry-run/plan path produces `PlannedOrders`.
  - Evidence: [src/monitoring/runner.rs:493-515](https://github.com/link-assistant/trader-bot/blob/6912b41/src/monitoring/runner.rs#L493-L515), [src/monitoring/runner.rs:570-580](https://github.com/link-assistant/trader-bot/blob/6912b41/src/monitoring/runner.rs#L570-L580)
- ✅ **AC-2** — The UI has a planned-orders panel.
  - Evidence: [web/app.js:747-800](https://github.com/link-assistant/trader-bot/blob/6912b41/web/app.js#L747-L800)

## Evidence

### Code

- [src/monitoring/runner.rs:493-515](https://github.com/link-assistant/trader-bot/blob/6912b41/src/monitoring/runner.rs#L493-L515)
- [src/monitoring/runner.rs:570-580](https://github.com/link-assistant/trader-bot/blob/6912b41/src/monitoring/runner.rs#L570-L580)
- [web/app.js:747-800](https://github.com/link-assistant/trader-bot/blob/6912b41/web/app.js#L747-L800)

### Tests / verification

- [refresh_once_records_planned_orders](https://github.com/link-assistant/trader-bot/blob/6912b41/src/monitoring/runner.rs#L718-L760)
- [plan-mode integration tests](https://github.com/link-assistant/trader-bot/blob/6912b41/tests/integration_test.rs#L296-L395)

### Documents

- [02 §R6](https://github.com/link-assistant/trader-bot/blob/6912b41/docs/case-studies/issue-14/02-requirements.md#L73-L87)

## Dependencies

- **Depends on:** REQ-019
- **Blocks:** REQ-033

## History

| Date | Change | Decision / reference |
| --- | --- | --- |
| 2026-12-12 | Extracted from R6. | DEC-012 |

## Notes

Delivered (dry-run and live paths both feed the panel).

