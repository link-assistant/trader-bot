---
id: REQ-016
title: Use React.js for the frontend
status: delivered
kind: constraint
priority: must
baseline_commit: 6912b41
last_reviewed: 2026-12-13
depends_on: []
blocks: ['REQ-001', 'REQ-019', 'REQ-033']
decisions: ['DEC-008', 'DEC-012']
open_issues: ['OI-012']
---

# REQ-016 — Use React.js for the frontend

**Status:** ✅ delivered  
**Kind:** constraint · **Priority:** must · **Baseline:** `6912b41` · **Last reviewed:** 2026-12-13

## Source

> … with React.js.

Source: [issue #14](https://github.com/link-assistant/trader-bot/issues/14) · decomposition: [DEC-012](../decisions.md#dec-012).

## Acceptance criteria

- ✅ **AC-1** — The UI is a React application.
  - Evidence: [web/index.html:9-21](https://github.com/link-assistant/trader-bot/blob/6912b41/web/index.html#L9-L21), [web/app.js:13-14](https://github.com/link-assistant/trader-bot/blob/6912b41/web/app.js#L13-L14)
- ✅ **AC-2** — React components own the panels and chart container.
  - Evidence: [component tree](https://github.com/link-assistant/trader-bot/blob/6912b41/web/app.js#L900-L1039)

## Evidence

### Code

- [web/index.html:9-21](https://github.com/link-assistant/trader-bot/blob/6912b41/web/index.html#L9-L21)
- [web/app.js:13-14](https://github.com/link-assistant/trader-bot/blob/6912b41/web/app.js#L13-L14)
- [web/app.js:900-1039](https://github.com/link-assistant/trader-bot/blob/6912b41/web/app.js#L900-L1039)

### Tests / verification

- [page renders](https://github.com/link-assistant/trader-bot/blob/6912b41/scripts/browser-smoke.mjs#L118-L190)

### Documents

- [02 §R7](https://github.com/link-assistant/trader-bot/blob/6912b41/docs/case-studies/issue-14/02-requirements.md#L88-L96)

## Dependencies

- **Depends on:** —
- **Blocks:** REQ-001, REQ-019, REQ-033

## History

| Date | Change | Decision / reference |
| --- | --- | --- |
| 2026-12-12 | Extracted from R7. Implemented as React 18 UMD + htm, no build step. | DEC-008 |

## Notes

React is used without JSX (htm tagged templates) and without a bundler. This is a legitimate React app, but if 'React.js' implied a Vite/JSX app, that expectation is unmet; recorded as OI-012.

## Open issues

- [OI-012](../open-issues.md#oi-012)

