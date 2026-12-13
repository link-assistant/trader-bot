---
id: REQ-025
title: Collect issue data into `docs/case-studies/issue-{id}`
status: delivered
kind: process
priority: must
baseline_commit: 6912b41
last_reviewed: 2026-12-13
depends_on: []
blocks: ['REQ-033']
decisions: ['DEC-012']
open_issues: []
---

# REQ-025 — Collect issue data into `docs/case-studies/issue-{id}`

**Status:** ✅ delivered  
**Kind:** process · **Priority:** must · **Baseline:** `6912b41` · **Last reviewed:** 2026-12-13

## Source

> We need to collect data related about the issue to this repository, make sure we compile that data to `./docs/case-studies/issue-{id}` folder …

Source: [issue #14](https://github.com/link-assistant/trader-bot/issues/14) · decomposition: [DEC-012](../decisions.md#dec-012).

## Acceptance criteria

- ✅ **AC-1** — The folder exists for issue 14.
  - Evidence: [docs/case-studies/issue-14/README.md:1-20](https://github.com/link-assistant/trader-bot/blob/6912b41/docs/case-studies/issue-14/README.md#L1-L20)
- ✅ **AC-2** — It contains metadata, verbatim body and repository context.
  - Evidence: [docs/case-studies/issue-14/01-issue-data.md:1-156](https://github.com/link-assistant/trader-bot/blob/6912b41/docs/case-studies/issue-14/01-issue-data.md#L1-L156)

## Evidence

### Code

- Not applicable (process requirement).

### Tests / verification

- No automated verification; evidence is documentary.

### Documents

- [docs/case-studies/issue-14/README.md:1-20](https://github.com/link-assistant/trader-bot/blob/6912b41/docs/case-studies/issue-14/README.md#L1-L20)
- [docs/case-studies/issue-14/01-issue-data.md:1-156](https://github.com/link-assistant/trader-bot/blob/6912b41/docs/case-studies/issue-14/01-issue-data.md#L1-L156)

## Dependencies

- **Depends on:** —
- **Blocks:** REQ-033

## History

| Date | Change | Decision / reference |
| --- | --- | --- |
| 2026-12-12 | Extracted from the issue body; delivered in the first PR commit. | DEC-012 |

## Notes

Delivered.

