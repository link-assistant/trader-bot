---
id: REQ-017
title: Use real-time crypto-exchange data in the view
status: delivered
kind: feature
priority: must
baseline_commit: 6912b41
last_reviewed: 2026-12-13
depends_on: []
blocks: ['REQ-024', 'REQ-033']
decisions: ['DEC-006', 'DEC-017', 'DEC-012']
open_issues: ['OI-003']
---

# REQ-017 — Use real-time crypto-exchange data in the view

**Status:** ✅ delivered  
**Kind:** feature · **Priority:** must · **Baseline:** `6912b41` · **Last reviewed:** 2026-12-13

## Source

> … which should use real time data from crypto exchanges …

Source: [issue #14](https://github.com/link-assistant/trader-bot/issues/14) · decomposition: [DEC-012](../decisions.md#dec-012).

## Acceptance criteria

- ✅ **AC-1** — Real-time exchange WebSocket feeds are opened.
  - Evidence: [web/streams.js:1-60](https://github.com/link-assistant/trader-bot/blob/6912b41/web/streams.js#L1-L60), [web/streams.js:156-290](https://github.com/link-assistant/trader-bot/blob/6912b41/web/streams.js#L156-L290)
- ✅ **AC-2** — Those real-time prices are used by the price chart / overlays.
  - Evidence: `StreamManager` elects the highest-priority live venue (`primaryVenue`) and reports throttled ticks via `onPrice` at [web/streams.js:310-360](https://github.com/link-assistant/trader-bot/blob/c129fcb/web/streams.js#L310-L360); the chart consumes them through `updateLivePrice` at [web/app.js:639-644](https://github.com/link-assistant/trader-bot/blob/c129fcb/web/app.js#L639-L644), wired at [web/app.js:1176-1185](https://github.com/link-assistant/trader-bot/blob/c129fcb/web/app.js#L1176-L1185) (gated on non-demo mode).
- ✅ **AC-3** — A backend live-price path exists for the chart.
  - Evidence: [src/prediction/binance.rs:87-180](https://github.com/link-assistant/trader-bot/blob/6912b41/src/prediction/binance.rs#L87-L180), `--monitor-live-prices` in [src/main.rs](https://github.com/link-assistant/trader-bot/blob/caa6cf3/src/main.rs#L336-L467)

## Evidence

### Code

- [web/streams.js:310-360 (`primaryVenue` election + `onPrice`)](https://github.com/link-assistant/trader-bot/blob/c129fcb/web/streams.js#L310-L360)
- [web/app.js:639-644 (`updateLivePrice`)](https://github.com/link-assistant/trader-bot/blob/c129fcb/web/app.js#L639-L644)
- [web/app.js:1176-1185 (stream → chart wiring)](https://github.com/link-assistant/trader-bot/blob/c129fcb/web/app.js#L1176-L1185)
- [src/prediction/binance.rs:87-180](https://github.com/link-assistant/trader-bot/blob/6912b41/src/prediction/binance.rs#L87-L180)

### Tests / verification

- [Binance ticker tests](https://github.com/link-assistant/trader-bot/blob/6912b41/src/prediction/binance.rs#L220-L265)
- [waits for `.stream-price`](https://github.com/link-assistant/trader-bot/blob/6912b41/scripts/browser-smoke.mjs#L118-L190)

### Documents

- [02 §R5](https://github.com/link-assistant/trader-bot/blob/6912b41/docs/case-studies/issue-14/02-requirements.md#L61-L72)
- [DEC-017 (supersedes DEC-006)](../decisions.md#dec-017)

## Dependencies

- **Depends on:** —
- **Blocks:** REQ-024, REQ-033

## History

| Date | Change | Decision / reference |
| --- | --- | --- |
| 2026-12-12 | Extracted from R5. | DEC-012 |
| 2026-12-12 | Browser WebSocket feeds added as a side panel, not as the chart data source. Scope decision recorded. | DEC-006 |
| 2026-12-13 | Delivered: the chart consumes live venue ticks via `primaryVenue`/`onPrice` → `updateLivePrice`; REST poll remains the historical backbone. | DEC-017 |

## Notes

The chart now has a real-time edge: WebSocket ticks from the highest-priority
live venue extend the price series as they arrive, while the REST poll keeps the
historical backbone. Demo mode is unaffected (no live overlay), keeping the
committed payload deterministic.

## Open issues

- [OI-003](../open-issues.md#oi-003) — resolved

