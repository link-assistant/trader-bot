---
id: REQ-028
title: List each and all requirements from the issue
status: delivered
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

**Status:** ✅ delivered  
**Kind:** process · **Priority:** must · **Baseline:** `6912b41` · **Last reviewed:** 2026-12-13

## Source

> … list of each and all requirements from the issue …

Source: [issue #14](https://github.com/link-assistant/trader-bot/issues/14) · decomposition: [DEC-012](../decisions.md#dec-012).

## Acceptance criteria

- ✅ **AC-1** — Every sentence/clause of the issue is represented by a requirement.
  - Evidence: the register splits the issue into 33 atomic requirements (REQ-001…REQ-033), including the title clause 'also add more monitoring systems' as [REQ-024](REQ-024-more-monitoring-systems.md); `02-requirements.md` carries a tracking note deferring to the register ([docs/case-studies/issue-14/02-requirements.md:7-12](https://github.com/link-assistant/trader-bot/blob/8a57c8a/docs/case-studies/issue-14/02-requirements.md#L7-L12))
- ✅ **AC-2** — Requirements are atomic and de-duplicated.
  - Evidence: R1's view/price/ranges/venue clauses are split into REQ-001/002/003/005; R5/R7 chart-venue overlap is split into REQ-013/014/017/018; R12's PR logistics vs completion are split into REQ-031/REQ-033. One file per requirement under [req/](req/).
- ✅ **AC-3** — Each requirement has a stable ID and acceptance criteria.
  - Evidence: every `req/REQ-*.md` file has frontmatter (`id`, `status`, `depends_on`, `blocks`, `decisions`, `open_issues`) and checkable acceptance criteria with pinned evidence; untestable phrasings ('and so on', 'across the world') are fixed to explicit checked subsets (REQ-023, REQ-018).

## Evidence

### Code

- Not applicable (process requirement).

### Tests / verification

- No automated verification; evidence is documentary. Cross-checks: `status.md` totals match the per-file frontmatter; `traceability.md` is generated from the files; `dependencies.md` edges match each file's `depends_on`.

### Documents

- [docs/case-studies/issue-14/02-requirements.md:1-165](https://github.com/link-assistant/trader-bot/blob/6912b41/docs/case-studies/issue-14/02-requirements.md#L1-L165)
- [requirements/README.md](README.md) (register index)

## Dependencies

- **Depends on:** —
- **Blocks:** REQ-033

## History

| Date | Change | Decision / reference |
| --- | --- | --- |
| 2026-12-12 | R1–R12 produced. | DEC-012 |
| 2026-12-13 | Completeness pass claimed all 12 delivered; this audit found the title requirement missing and the list non-atomic. | DEC-012 |
| 2026-12-13 | Delivered: the 33-requirement register covers every clause (including the title clause as REQ-024), is atomic/de-duplicated, and gives each requirement a stable ID with checkable criteria. | DEC-012 |

## Notes

The process requirement is met by the register itself: 'each and all' clauses
are enumerated, de-duplicated, and each has an ID plus testable acceptance
criteria. The narrative R1–R12 list remains as a summary, explicitly deferred
to the register.

## Open issues

- [OI-004](../open-issues.md#oi-004) — resolved
- [OI-007](../open-issues.md#oi-007) — resolved

