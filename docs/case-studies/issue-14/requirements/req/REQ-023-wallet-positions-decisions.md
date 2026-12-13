---
id: REQ-023
title: Show wallet, positions, account grouping and strategy decisions ('and so on')
status: partial
kind: feature
priority: should
baseline_commit: 6912b41
last_reviewed: 2026-12-13
depends_on: ['REQ-019']
blocks: ['REQ-033']
decisions: ['DEC-005', 'DEC-012']
open_issues: ['OI-005']
---

# REQ-023 — Show wallet, positions, account grouping and strategy decisions ('and so on')

**Status:** ◐ partial  
**Kind:** feature · **Priority:** should · **Baseline:** `6912b41` · **Last reviewed:** 2026-12-13

## Source

> … and so on.

Source: [issue #14](https://github.com/link-assistant/trader-bot/issues/14) · decomposition: [DEC-012](../decisions.md#dec-012).

## Acceptance criteria

- ✅ **AC-1** — Wallet and positions are shown.
  - Evidence: [web/app.js:627-701](https://github.com/link-assistant/trader-bot/blob/6912b41/web/app.js#L627-L701)
- ✅ **AC-2** — Account grouping is shown for planned orders.
  - Evidence: [web/app.js:747-800](https://github.com/link-assistant/trader-bot/blob/6912b41/web/app.js#L747-L800)
- ❌ **AC-3** — Strategy decisions/reasons are surfaced.
  - Evidence: The planned-order reason exists in the domain model but the monitoring payload/UI do not expose a strategy-decision log.

## Evidence

### Code

- [web/app.js:627-701](https://github.com/link-assistant/trader-bot/blob/6912b41/web/app.js#L627-L701)
- [web/app.js:747-800](https://github.com/link-assistant/trader-bot/blob/6912b41/web/app.js#L747-L800)
- [src/monitoring/runner.rs:543-567](https://github.com/link-assistant/trader-bot/blob/6912b41/src/monitoring/runner.rs#L543-L567)

### Tests / verification

- [trading test records wallet/positions](https://github.com/link-assistant/trader-bot/blob/6912b41/src/monitoring/runner.rs#L718-L783)

### Documents

- [02 §R6](https://github.com/link-assistant/trader-bot/blob/6912b41/docs/case-studies/issue-14/02-requirements.md#L73-L87)

## Dependencies

- **Depends on:** REQ-019
- **Blocks:** REQ-033

## History

| Date | Change | Decision / reference |
| --- | --- | --- |
| 2026-12-12 | Extracted from R6's 'and so on'. | DEC-012 |

## Notes

Wallet/positions delivered; strategy decisions are not. 'And so on' is unbounded, so the register fixes the checked subset explicitly.

## Open issues

- [OI-005](../open-issues.md#oi-005)

