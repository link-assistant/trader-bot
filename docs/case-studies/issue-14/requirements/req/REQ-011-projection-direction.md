---
id: REQ-011
title: The projection points toward the likely stripes
status: delivered
kind: feature
priority: must
baseline_commit: 6912b41
last_reviewed: 2026-12-13
depends_on: ['REQ-003', 'REQ-010']
blocks: ['REQ-033']
decisions: ['DEC-004', 'DEC-012']
open_issues: ['OI-008']
---

# REQ-011 — The projection points toward the likely stripes

**Status:** ✅ delivered  
**Kind:** feature · **Priority:** must · **Baseline:** `6912b41` · **Last reviewed:** 2026-12-13

## Source

> … in a direction of these likely stripes …

Source: [issue #14](https://github.com/link-assistant/trader-bot/issues/14) · decomposition: [DEC-012](../decisions.md#dec-012).

## Acceptance criteria

- ✅ **AC-1** — The projection target is the midpoint of the most likely current band.
  - Evidence: [web/app.js:499-514](https://github.com/link-assistant/trader-bot/blob/6912b41/web/app.js#L499-L514)
- ✅ **AC-2** — The projection starts at the last rendered price.
  - Evidence: [web/app.js:502-511](https://github.com/link-assistant/trader-bot/blob/6912b41/web/app.js#L502-L511)

## Evidence

### Code

- [web/app.js:499-514](https://github.com/link-assistant/trader-bot/blob/6912b41/web/app.js#L499-L514)

### Tests / verification

- [no projection assertion](https://github.com/link-assistant/trader-bot/blob/6912b41/scripts/browser-smoke.mjs#L118-L190)

### Documents

- [02 §R3](https://github.com/link-assistant/trader-bot/blob/6912b41/docs/case-studies/issue-14/02-requirements.md#L34-L46)

## Dependencies

- **Depends on:** REQ-003, REQ-010
- **Blocks:** REQ-033

## History

| Date | Change | Decision / reference |
| --- | --- | --- |
| 2026-12-12 | Extracted from R3. | DEC-012 |

## Notes

Direction is deterministic from the latest bands; no unit test of the chosen target.

## Open issues

- [OI-008](../open-issues.md#oi-008)

