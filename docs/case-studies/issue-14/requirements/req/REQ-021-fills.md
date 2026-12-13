---
id: REQ-021
title: Show order fills
status: delivered
kind: feature
priority: should
baseline_commit: 6912b41
last_reviewed: 2026-12-13
depends_on: ['REQ-019', 'REQ-020']
blocks: ['REQ-033']
decisions: ['DEC-005', 'DEC-012']
open_issues: ['OI-005']
---

# REQ-021 — Show order fills

**Status:** ✅ delivered  
**Kind:** feature · **Priority:** should · **Baseline:** `6912b41` · **Last reviewed:** 2026-12-13

## Source

> … how it trades … (02 §R6 AC1: orders placed, status lifecycle, fills)

Source: [issue #14](https://github.com/link-assistant/trader-bot/issues/14) · decomposition: [DEC-012](../decisions.md#dec-012).

## Acceptance criteria

- ✅ **AC-1** — Each order row exposes filled/quantity lots and average fill price.
  - Evidence: [web/app.js:702-746](https://github.com/link-assistant/trader-bot/blob/6912b41/web/app.js#L702-L746)
- ✅ **AC-2** — Trade markers annotate the price chart.
  - Evidence: [web/app.js:326-345](https://github.com/link-assistant/trader-bot/blob/6912b41/web/app.js#L326-L345), [web/app.js:585-586](https://github.com/link-assistant/trader-bot/blob/6912b41/web/app.js#L585-L586)

## Evidence

### Code

- [src/monitoring/state.rs:160-230](https://github.com/link-assistant/trader-bot/blob/6912b41/src/monitoring/state.rs#L160-L230)
- [web/app.js:326-345](https://github.com/link-assistant/trader-bot/blob/6912b41/web/app.js#L326-L345)
- [web/app.js:702-746](https://github.com/link-assistant/trader-bot/blob/6912b41/web/app.js#L702-L746)

### Tests / verification

- [asserts trades have filled_lots > 0](https://github.com/link-assistant/trader-bot/blob/6912b41/src/monitoring/runner.rs#L760-L783)

### Documents

- [02 §R6](https://github.com/link-assistant/trader-bot/blob/6912b41/docs/case-studies/issue-14/02-requirements.md#L73-L87)

## Dependencies

- **Depends on:** REQ-019, REQ-020
- **Blocks:** REQ-033

## History

| Date | Change | Decision / reference |
| --- | --- | --- |
| 2026-12-12 | Extracted from R6. | DEC-012 |

## Notes

Delivered for simulated fills.

## Open issues

- [OI-005](../open-issues.md#oi-005)

