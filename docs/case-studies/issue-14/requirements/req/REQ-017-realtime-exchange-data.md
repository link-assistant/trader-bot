---
id: REQ-017
title: Use real-time crypto-exchange data in the view
status: partial
kind: feature
priority: must
baseline_commit: 6912b41
last_reviewed: 2026-12-13
depends_on: []
blocks: ['REQ-024', 'REQ-033']
decisions: ['DEC-006', 'DEC-012']
open_issues: ['OI-003']
---

# REQ-017 — Use real-time crypto-exchange data in the view

**Status:** ◐ partial  
**Kind:** feature · **Priority:** must · **Baseline:** `6912b41` · **Last reviewed:** 2026-12-13

## Source

> … which should use real time data from crypto exchanges …

Source: [issue #14](https://github.com/link-assistant/trader-bot/issues/14) · decomposition: [DEC-012](../decisions.md#dec-012).

## Acceptance criteria

- ✅ **AC-1** — Real-time exchange WebSocket feeds are opened.
  - Evidence: [web/streams.js:1-60](https://github.com/link-assistant/trader-bot/blob/6912b41/web/streams.js#L1-L60), [web/streams.js:156-290](https://github.com/link-assistant/trader-bot/blob/6912b41/web/streams.js#L156-L290)
- ❌ **AC-2** — Those real-time prices are used by the price chart / overlays.
  - Evidence: Streams feed only the side panel ([web/app.js:10-10](https://github.com/link-assistant/trader-bot/blob/6912b41/web/app.js#L10-L10), [web/app.js:1030-1035](https://github.com/link-assistant/trader-bot/blob/6912b41/web/app.js#L1030-L1035)); the chart polls REST every 5 s ([web/app.js:16-18](https://github.com/link-assistant/trader-bot/blob/6912b41/web/app.js#L16-L18)).
- ✅ **AC-3** — A backend live-price path exists for the chart.
  - Evidence: [src/prediction/binance.rs:87-180](https://github.com/link-assistant/trader-bot/blob/6912b41/src/prediction/binance.rs#L87-L180), [src/main.rs:493-495](https://github.com/link-assistant/trader-bot/blob/6912b41/src/main.rs#L493-L495)

## Evidence

### Code

- [web/streams.js:1-60](https://github.com/link-assistant/trader-bot/blob/6912b41/web/streams.js#L1-L60)
- [web/app.js:16-18](https://github.com/link-assistant/trader-bot/blob/6912b41/web/app.js#L16-L18)
- [src/prediction/binance.rs:87-180](https://github.com/link-assistant/trader-bot/blob/6912b41/src/prediction/binance.rs#L87-L180)

### Tests / verification

- [Binance ticker tests](https://github.com/link-assistant/trader-bot/blob/6912b41/src/prediction/binance.rs#L220-L265)
- [waits for `.stream-price`](https://github.com/link-assistant/trader-bot/blob/6912b41/scripts/browser-smoke.mjs#L118-L190)

### Documents

- [02 §R5](https://github.com/link-assistant/trader-bot/blob/6912b41/docs/case-studies/issue-14/02-requirements.md#L61-L72)

## Dependencies

- **Depends on:** —
- **Blocks:** REQ-024, REQ-033

## History

| Date | Change | Decision / reference |
| --- | --- | --- |
| 2026-12-12 | Extracted from R5. | DEC-012 |
| 2026-12-12 | Browser WebSocket feeds added as a side panel, not as the chart data source. Scope decision recorded. | DEC-006 |

## Notes

The page displays real-time exchange data and the chart can use live Binance REST tickers, but the chart does not consume the WebSocket stream. Whether that satisfies 'the custom view uses real-time data' is a judgement call; we mark it partial.

## Open issues

- [OI-003](../open-issues.md#oi-003)

