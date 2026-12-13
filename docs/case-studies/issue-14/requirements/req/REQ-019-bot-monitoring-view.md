---
id: REQ-019
title: A monitoring view for the trading bot
status: delivered
kind: feature
priority: must
baseline_commit: 6912b41
last_reviewed: 2026-12-13
depends_on: ['REQ-015', 'REQ-016']
blocks: ['REQ-020', 'REQ-021', 'REQ-022', 'REQ-023', 'REQ-024', 'REQ-033']
decisions: ['DEC-005', 'DEC-016', 'DEC-012']
open_issues: ['OI-005']
---

# REQ-019 — A monitoring view for the trading bot

**Status:** ✅ delivered (scoped: configured account; exchange simulated — see DEC-016)  
**Kind:** feature · **Priority:** must · **Baseline:** `6912b41` · **Last reviewed:** 2026-12-13

## Source

> We also may need to have a monitoring view for our trading bot solution, so we can see how it trades …

Source: [issue #14](https://github.com/link-assistant/trader-bot/issues/14) · decomposition: [DEC-012](../decisions.md#dec-012).

## Acceptance criteria

- ✅ **AC-1** — A bot panel shows trading activity.
  - Evidence: [web/app.js:627-780](https://github.com/link-assistant/trader-bot/blob/6912b41/web/app.js#L627-L780) (panels unchanged at baseline), wired in the App at [web/app.js:1186-1197](https://github.com/link-assistant/trader-bot/blob/c129fcb/web/app.js#L1186-L1197)
- ✅ **AC-2** — The panel monitors the bot's configured accounts (account id + desired allocation).
  - Evidence: monitor mode loads the configuration first and selects the account with `--monitor-account` / first configured account at [src/main.rs:336-357](https://github.com/link-assistant/trader-bot/blob/ce725fd/src/main.rs#L336-L357) and [src/main.rs:485-507](https://github.com/link-assistant/trader-bot/blob/ce725fd/src/main.rs#L485-L507); the panel trades that account's configured `desired_allocation` as its rebalance target ([src/main.rs:345-357](https://github.com/link-assistant/trader-bot/blob/ce725fd/src/main.rs#L345-L357)); flag at [src/cli.rs:96-102](https://github.com/link-assistant/trader-bot/blob/caa6cf3/src/cli.rs#L96-L102).
  - **Scope note (ratified):** the exchange remains a `SimulatedExchange`. Every live exchange adapter in the crate (`BinanceAdapter`, `InteractiveBrokersAdapter`, `TBankAdapter`) is an explicit placeholder and `run_with_config` does not wire them either, so no real exchange exists to monitor. DEC-016 records this limitation explicitly; live-adapter wiring is future work outside issue #14.

## Evidence

### Code

- [src/main.rs:336-357 (config-first monitor mode + configured allocation)](https://github.com/link-assistant/trader-bot/blob/ce725fd/src/main.rs#L336-L357)
- [src/main.rs:485-507 (`select_monitor_account` returns id + allocation)](https://github.com/link-assistant/trader-bot/blob/ce725fd/src/main.rs#L485-L507)
- [src/cli.rs:96-102 (`--monitor-account`)](https://github.com/link-assistant/trader-bot/blob/caa6cf3/src/cli.rs#L96-L102)
- [src/monitoring/runner.rs:524-622 (trading refresh against the selected account)](https://github.com/link-assistant/trader-bot/blob/fdcf629/src/monitoring/runner.rs#L524-L622)

### Tests / verification

- [trading_mode_records_wallet_positions_and_orders](https://github.com/link-assistant/trader-bot/blob/fdcf629/src/monitoring/runner.rs#L815-L852)
- Manual: `--config` with a `desired_allocation` logged "Monitoring configured account: bot-main" / "Using configured target allocation: 2"; `--monitor-account second` selected the second account (2026-12-13). Config-less monitor still works (release smoke compatible).

### Documents

- [02 §R6](https://github.com/link-assistant/trader-bot/blob/6912b41/docs/case-studies/issue-14/02-requirements.md#L73-L87)
- [DEC-016 (supersedes DEC-005)](../decisions.md#dec-016)

## Dependencies

- **Depends on:** REQ-015, REQ-016
- **Blocks:** REQ-020, REQ-021, REQ-022, REQ-023, REQ-024, REQ-033

## History

| Date | Change | Decision / reference |
| --- | --- | --- |
| 2026-12-12 | Extracted from R6. | DEC-012 |
| 2026-12-13 | Scope decided: monitor runs a simulated account so the view works end-to-end without the live exchange adapter. The real bot is not monitored. Tracked. | DEC-005 |
| 2026-12-13 | Delivered (scoped): monitor loads the config, `--monitor-account` selects the account, and the panel trades the configured account's own allocation. Exchange stays simulated because no live adapter exists; limitation recorded in DEC-016. | DEC-016 |

## Notes

The panel and the trading engine integration are real, and the panel now watches
the user's **configured account and its targets**. "Our trading bot solution" is
monitored at the account level; the exchange leg is simulated because the crate
has no live exchange adapter (placeholders with TODOs, unwired even in
`run_with_config`). This is stated openly rather than papered over.

## Open issues

- [OI-005](../open-issues.md#oi-005) — resolved (scoped)

