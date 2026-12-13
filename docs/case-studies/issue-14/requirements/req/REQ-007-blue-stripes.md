---
id: REQ-007
title: Stripes use a blue hue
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

# REQ-007 — Stripes use a blue hue

**Status:** ✅ delivered  
**Kind:** feature · **Priority:** must · **Baseline:** `6912b41` · **Last reviewed:** 2026-12-13

## Source

> … show price ranges in blue horizontal stripes …

Source: [issue #14](https://github.com/link-assistant/trader-bot/issues/14) · decomposition: [DEC-012](../decisions.md#dec-012).

## Acceptance criteria

- ✅ **AC-1** — The stripe shader uses blue RGB values.
  - Evidence: [rgba(41, 98, 255, alpha)](https://github.com/link-assistant/trader-bot/blob/6912b41/web/app.js#L395-L404)
- ✅ **AC-2** — The price line is a contrasting colour, not the same blue.
  - Evidence: [amber #ffb74d](https://github.com/link-assistant/trader-bot/blob/6912b41/web/app.js#L372-L376)

## Evidence

### Code

- [web/app.js:395-404](https://github.com/link-assistant/trader-bot/blob/6912b41/web/app.js#L395-L404)
- [web/app.js:372-376](https://github.com/link-assistant/trader-bot/blob/6912b41/web/app.js#L372-L376)

### Tests / verification

- [no colour assertion](https://github.com/link-assistant/trader-bot/blob/6912b41/scripts/browser-smoke.mjs#L118-L190)

### Documents

- [02 §R2](https://github.com/link-assistant/trader-bot/blob/6912b41/docs/case-studies/issue-14/02-requirements.md#L21-L32)

## Dependencies

- **Depends on:** REQ-006
- **Blocks:** REQ-033

## History

| Date | Change | Decision / reference |
| --- | --- | --- |
| 2026-12-12 | Extracted from R2; price line retinted amber during review item 8. | DEC-004 |

## Notes

Colour is literal in the shader; not covered by an automated pixel/colour assertion.

## Open issues

- [OI-008](../open-issues.md#oi-008)

