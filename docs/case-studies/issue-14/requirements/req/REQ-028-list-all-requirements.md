---
id: REQ-028
title: List each and all requirements from the issue
status: partial
kind: process
priority: must
baseline_commit: 6912b41
last_reviewed: 2026-12-13
depends_on: []
blocks: ['REQ-033']
decisions: ['DEC-012', 'DEC-014']
open_issues: ['OI-004', 'OI-007']
---

# REQ-028 — List each and all requirements from the issue

**Status:** ◐ partial  
**Kind:** process · **Priority:** must · **Baseline:** `6912b41` · **Last reviewed:** 2026-12-13

## Source

> … list of each and all requirements from the issue …

Source: [issue #14](https://github.com/link-assistant/trader-bot/issues/14) · decomposition: [DEC-012](../decisions.md#dec-012).

## Acceptance criteria

- ◐ **AC-1** — Every sentence/clause of the issue is represented by a requirement.
  - Evidence: R1–R12 cover the body, but the title clause 'also add more monitoring systems' has no numbered requirement in 02-requirements.md. See [docs/case-studies/issue-14/02-requirements.md:1-165](https://github.com/link-assistant/trader-bot/blob/6912b41/docs/case-studies/issue-14/02-requirements.md#L1-L165)
- ❌ **AC-2** — Requirements are atomic and de-duplicated.
  - Evidence: R1 mixes view, price, ranges and (implicitly) venues; R5 and R7 overlap the chart/venue clauses; R12 mixes PR logistics with completion. This register splits them.
- ◐ **AC-3** — Each requirement has a stable ID and acceptance criteria.
  - Evidence: R1–R12 have IDs; some acceptance criteria are not testable ('and so on', 'across the world').

## Evidence

### Code

- Not applicable (process requirement).

### Tests / verification

- No automated verification; evidence is documentary.

### Documents

- [docs/case-studies/issue-14/02-requirements.md:1-165](https://github.com/link-assistant/trader-bot/blob/6912b41/docs/case-studies/issue-14/02-requirements.md#L1-L165)

## Dependencies

- **Depends on:** —
- **Blocks:** REQ-033

## History

| Date | Change | Decision / reference |
| --- | --- | --- |
| 2026-12-12 | R1–R12 produced. | DEC-012 |
| 2026-12-13 | Completeness pass claimed all 12 delivered; this audit found the title requirement missing and the list non-atomic. | DEC-012 |

## Notes

The process requirement is partially met: the list exists, but it is not 'each and all' in the strict sense the issue asks for.

## Open issues

- [OI-004](../open-issues.md#oi-004)
- [OI-007](../open-issues.md#oi-007)

