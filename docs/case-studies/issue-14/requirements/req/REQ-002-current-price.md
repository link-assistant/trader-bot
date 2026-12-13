---
id: REQ-002
title: Show the current crypto price (BTC as the reference example)
status: delivered
kind: feature
priority: must
baseline_commit: 6912b41
last_reviewed: 2026-12-13
depends_on: []
blocks: ['REQ-001', 'REQ-004', 'REQ-010', 'REQ-033']
decisions: ['DEC-003', 'DEC-006', 'DEC-012']
open_issues: []
---

# REQ-002 — Show the current crypto price (BTC as the reference example)

**Status:** ✅ delivered  
**Kind:** feature · **Priority:** must · **Baseline:** `6912b41` · **Last reviewed:** 2026-12-13

## Source

> For example we have bitcoin price, and we should be able to see …

Source: [issue #14](https://github.com/link-assistant/trader-bot/issues/14) · decomposition: [DEC-012](../decisions.md#dec-012).

## Acceptance criteria

- ✅ **AC-1** — The chart plots a price time series for the tracked symbol.
  - Evidence: [src/monitoring/runner.rs:378-392](https://github.com/link-assistant/trader-bot/blob/6912b41/src/monitoring/runner.rs#L378-L392), [web/app.js:436-483](https://github.com/link-assistant/trader-bot/blob/6912b41/web/app.js#L436-L483)
- ✅ **AC-2** — The current/last price is distinguishable from prediction-market overlays.
  - Evidence: [amber price line](https://github.com/link-assistant/trader-bot/blob/6912b41/web/app.js#L372-L376)
- ✅ **AC-3** — BTC-USD is the default reference symbol in simulated mode.
  - Evidence: [src/main.rs:359-367](https://github.com/link-assistant/trader-bot/blob/6912b41/src/main.rs#L359-L367)

## Evidence

### Code

- [src/monitoring/runner.rs:378-392](https://github.com/link-assistant/trader-bot/blob/6912b41/src/monitoring/runner.rs#L378-L392)
- [web/app.js:372-376](https://github.com/link-assistant/trader-bot/blob/6912b41/web/app.js#L372-L376)
- [src/main.rs:359-367](https://github.com/link-assistant/trader-bot/blob/6912b41/src/main.rs#L359-L367)

### Tests / verification

- [refresh_once_populates_prices_and_predictions](https://github.com/link-assistant/trader-bot/blob/6912b41/src/monitoring/runner.rs#L660-L688)
- [asserts first/last rendered price is in viewport](https://github.com/link-assistant/trader-bot/blob/6912b41/scripts/browser-smoke.mjs#L141-L190)

### Documents

- [02 §R1](https://github.com/link-assistant/trader-bot/blob/6912b41/docs/case-studies/issue-14/02-requirements.md#L8-L20)

## Dependencies

- **Depends on:** —
- **Blocks:** REQ-001, REQ-004, REQ-010, REQ-033

## History

| Date | Change | Decision / reference |
| --- | --- | --- |
| 2026-12-12 | Extracted as the price half of R1. | DEC-012 |

## Notes

Prices come from the simulated exchange, or from Binance REST when `--monitor-live-prices` is set. The browser WebSocket panel is display-only (see REQ-017).

