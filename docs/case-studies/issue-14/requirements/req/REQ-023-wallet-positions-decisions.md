---
id: REQ-023
title: Show wallet, positions, account grouping and strategy decisions ('and so on')
status: delivered
kind: feature
priority: should
baseline_commit: 6912b41
last_reviewed: 2026-12-13
depends_on: ['REQ-019']
blocks: ['REQ-033']
decisions: ['DEC-005', 'DEC-016', 'DEC-012']
open_issues: ['OI-005']
---

# REQ-023 — Show wallet, positions, account grouping and strategy decisions ('and so on')

**Status:** ✅ delivered  
**Kind:** feature · **Priority:** should · **Baseline:** `6912b41` · **Last reviewed:** 2026-12-13

## Source

> … and so on.

Source: [issue #14](https://github.com/link-assistant/trader-bot/issues/14) · decomposition: [DEC-012](../decisions.md#dec-012).

## Acceptance criteria

- ✅ **AC-1** — Wallet and positions are shown.
  - Evidence: [web/app.js:627-701](https://github.com/link-assistant/trader-bot/blob/6912b41/web/app.js#L627-L701)
- ✅ **AC-2** — Account grouping is shown for planned orders.
  - Evidence: [web/app.js:747-800](https://github.com/link-assistant/trader-bot/blob/6912b41/web/app.js#L747-L800)
- ✅ **AC-3** — Strategy decisions/reasons are surfaced.
  - Evidence: `DecisionSnapshot` (symbol, exchange, direction, lots, reason, decided_at) at [src/monitoring/state.rs:239-252](https://github.com/link-assistant/trader-bot/blob/fdcf629/src/monitoring/state.rs#L239-L252); `plan_to_decisions` records direction, lots, symbol, exchange, current→target drift and priority for every rebalance action at [src/monitoring/runner.rs:623-649](https://github.com/link-assistant/trader-bot/blob/fdcf629/src/monitoring/runner.rs#L623-L649); recorded in both dry-run and live paths ([src/monitoring/runner.rs:535](https://github.com/link-assistant/trader-bot/blob/fdcf629/src/monitoring/runner.rs#L535), [src/monitoring/runner.rs:555](https://github.com/link-assistant/trader-bot/blob/fdcf629/src/monitoring/runner.rs#L555)); exposed via `GET /api/v1/decisions` at [src/monitoring/server.rs:315-318](https://github.com/link-assistant/trader-bot/blob/fdcf629/src/monitoring/server.rs#L315-L318); rendered by `DecisionsPanel` at [web/app.js:901-944](https://github.com/link-assistant/trader-bot/blob/c129fcb/web/app.js#L901-L944).

## Evidence

### Code

- [web/app.js:627-701](https://github.com/link-assistant/trader-bot/blob/6912b41/web/app.js#L627-L701)
- [web/app.js:747-800](https://github.com/link-assistant/trader-bot/blob/6912b41/web/app.js#L747-L800)
- [src/monitoring/runner.rs:623-649 (`plan_to_decisions`)](https://github.com/link-assistant/trader-bot/blob/fdcf629/src/monitoring/runner.rs#L623-L649)
- [src/monitoring/state.rs:598-610 (`set_decisions` / `decisions`, capped at 200)](https://github.com/link-assistant/trader-bot/blob/fdcf629/src/monitoring/state.rs#L598-L610)
- [web/app.js:901-944 (`DecisionsPanel`)](https://github.com/link-assistant/trader-bot/blob/c129fcb/web/app.js#L901-L944)

### Tests / verification

- [trading test records wallet/positions](https://github.com/link-assistant/trader-bot/blob/fdcf629/src/monitoring/runner.rs#L815-L852)
- Demo payload carries 2 decisions with full reason strings (CI-checked byte-identical export).

### Documents

- [02 §R6](https://github.com/link-assistant/trader-bot/blob/6912b41/docs/case-studies/issue-14/02-requirements.md#L73-L87)
- [DEC-016](../decisions.md#dec-016)

## Dependencies

- **Depends on:** REQ-019
- **Blocks:** REQ-033

## History

| Date | Change | Decision / reference |
| --- | --- | --- |
| 2026-12-12 | Extracted from R6's 'and so on'. | DEC-012 |
| 2026-12-13 | Delivered: strategy decision log (`plan_to_decisions` → `DecisionSnapshot` → `/api/v1/decisions` → `DecisionsPanel`) recorded in dry-run and live paths. | DEC-016 |

## Notes

Wallet/positions and the strategy decision log are delivered. 'And so on' is
unbounded, so the register fixes the checked subset explicitly.

## Open issues

- [OI-005](../open-issues.md#oi-005) — resolved (scoped)

