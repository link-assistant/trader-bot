---
id: REQ-019
title: A monitoring view for the trading bot
status: partial
kind: feature
priority: must
baseline_commit: 6912b41
last_reviewed: 2026-12-13
depends_on: ['REQ-015', 'REQ-016']
blocks: ['REQ-020', 'REQ-021', 'REQ-022', 'REQ-023', 'REQ-024', 'REQ-033']
decisions: ['DEC-005', 'DEC-012']
open_issues: ['OI-005']
---

# REQ-019 — A monitoring view for the trading bot

**Status:** ◐ partial  
**Kind:** feature · **Priority:** must · **Baseline:** `6912b41` · **Last reviewed:** 2026-12-13

## Source

> We also may need to have a monitoring view for our trading bot solution, so we can see how it trades …

Source: [issue #14](https://github.com/link-assistant/trader-bot/issues/14) · decomposition: [DEC-012](../decisions.md#dec-012).

## Acceptance criteria

- ✅ **AC-1** — A bot panel shows trading activity.
  - Evidence: [web/app.js:627-780](https://github.com/link-assistant/trader-bot/blob/6912b41/web/app.js#L627-L780), [web/app.js:1030-1035](https://github.com/link-assistant/trader-bot/blob/6912b41/web/app.js#L1030-L1035)
- ❌ **AC-2** — The panel monitors the bot's configured accounts/exchange.
  - Evidence: Monitor mode creates a private simulated account (`monitor_account`) and never loads the bot's configured accounts/exchange. [src/main.rs:382-398](https://github.com/link-assistant/trader-bot/blob/6912b41/src/main.rs#L382-L398), [src/main.rs:489-491](https://github.com/link-assistant/trader-bot/blob/6912b41/src/main.rs#L489-L491)

## Evidence

### Code

- [src/main.rs:382-398](https://github.com/link-assistant/trader-bot/blob/6912b41/src/main.rs#L382-L398)
- [src/monitoring/runner.rs:491-540](https://github.com/link-assistant/trader-bot/blob/6912b41/src/monitoring/runner.rs#L491-L540)
- [web/app.js:627-780](https://github.com/link-assistant/trader-bot/blob/6912b41/web/app.js#L627-L780)

### Tests / verification

- [refresh_once_records_planned_orders / trading test](https://github.com/link-assistant/trader-bot/blob/6912b41/src/monitoring/runner.rs#L718-L783)

### Documents

- [02 §R6](https://github.com/link-assistant/trader-bot/blob/6912b41/docs/case-studies/issue-14/02-requirements.md#L73-L87)

## Dependencies

- **Depends on:** REQ-015, REQ-016
- **Blocks:** REQ-020, REQ-021, REQ-022, REQ-023, REQ-024, REQ-033

## History

| Date | Change | Decision / reference |
| --- | --- | --- |
| 2026-12-12 | Extracted from R6. | DEC-012 |
| 2026-12-13 | Scope decided: monitor runs a simulated account so the view works end-to-end without the live exchange adapter. The real bot is not monitored. Tracked. | DEC-005 |

## Notes

The panel and the trading engine integration are real; the account is simulated. If 'our trading bot solution' means the user's running bot, this is partial.

## Open issues

- [OI-005](../open-issues.md#oi-005)

