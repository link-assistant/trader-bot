---
id: REQ-008
title: Stripe opacity encodes likelihood (less transparent = more likely)
status: delivered
kind: feature
priority: must
baseline_commit: 6912b41
last_reviewed: 2026-12-13
depends_on: ['REQ-006']
blocks: ['REQ-033']
decisions: ['DEC-004', 'DEC-012']
open_issues: ['OI-008']
---

# REQ-008 — Stripe opacity encodes likelihood (less transparent = more likely)

**Status:** ✅ delivered  
**Kind:** feature · **Priority:** must · **Baseline:** `6912b41` · **Last reviewed:** 2026-12-13

## Source

> … where less transparent stripe region is more likely region.

Source: [issue #14](https://github.com/link-assistant/trader-bot/issues/14) · decomposition: [DEC-012](../decisions.md#dec-012).

## Acceptance criteria

- ✅ **AC-1** — Opacity is a monotonic function of the band's likelihood mass.
  - Evidence: [web/app.js:389-409](https://github.com/link-assistant/trader-bot/blob/6912b41/web/app.js#L389-L409)
- ✅ **AC-2** — Zero-mass cells are fully transparent.
  - Evidence: [web/app.js:396-399](https://github.com/link-assistant/trader-bot/blob/6912b41/web/app.js#L396-L399)
- ✅ **AC-3** — The alpha ramp has visible contrast (bounded, equal-step).
  - Evidence: [web/app.js:389-409](https://github.com/link-assistant/trader-bot/blob/6912b41/web/app.js#L389-L409) (ramp constants at [web/app.js:20-60](https://github.com/link-assistant/trader-bot/blob/6912b41/web/app.js#L20-L60))

## Evidence

### Code

- [web/app.js:389-409](https://github.com/link-assistant/trader-bot/blob/6912b41/web/app.js#L389-L409)
- [web/app.js:20-60](https://github.com/link-assistant/trader-bot/blob/6912b41/web/app.js#L20-L60)

### Tests / verification

- [no alpha assertion](https://github.com/link-assistant/trader-bot/blob/6912b41/scripts/browser-smoke.mjs#L118-L190)

### Documents

- [02 §R2](https://github.com/link-assistant/trader-bot/blob/6912b41/docs/case-studies/issue-14/02-requirements.md#L21-L32)

## Dependencies

- **Depends on:** REQ-006
- **Blocks:** REQ-033

## History

| Date | Change | Decision / reference |
| --- | --- | --- |
| 2026-12-12 | Extracted from R2. | DEC-012 |
| 2026-12-12 | Alpha cap lowered from 0.90 to 0.45 and equal-step ramp introduced. | DEC-004 |

## Notes

The mapping is implemented but not unit-tested in JS; a pure `alphaFor(mass)` function plus a unit test would make it regression-proof.

## Open issues

- [OI-008](../open-issues.md#oi-008)

