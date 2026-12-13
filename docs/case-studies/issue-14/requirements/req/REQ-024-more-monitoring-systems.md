---
id: REQ-024
title: Add more monitoring systems beyond the web view
status: partial
kind: feature
priority: must
baseline_commit: 6912b41
last_reviewed: 2026-12-13
depends_on: ['REQ-017', 'REQ-018', 'REQ-019']
blocks: ['REQ-033']
decisions: ['DEC-011', 'DEC-012']
open_issues: ['OI-004']
---

# REQ-024 — Add more monitoring systems beyond the web view

**Status:** ◐ partial  
**Kind:** feature · **Priority:** must · **Baseline:** `6912b41` · **Last reviewed:** 2026-12-13

## Source

> … and also add more monitoring systems (issue title).

Source: [issue #14](https://github.com/link-assistant/trader-bot/issues/14) · decomposition: [DEC-012](../decisions.md#dec-012).

## Acceptance criteria

- ✅ **AC-1** — Per-feed health with staleness/connectivity is exposed.
  - Evidence: [src/monitoring/server.rs:117-128](https://github.com/link-assistant/trader-bot/blob/6912b41/src/monitoring/server.rs#L117-L128)
- ✅ **AC-2** — Prometheus-format metrics are exposed.
  - Evidence: [src/monitoring/server.rs:130-139](https://github.com/link-assistant/trader-bot/blob/6912b41/src/monitoring/server.rs#L130-L139), [src/monitoring/server.rs:141-215](https://github.com/link-assistant/trader-bot/blob/6912b41/src/monitoring/server.rs#L141-L215)
- ✅ **AC-3** — A UI health panel exists.
  - Evidence: [web/app.js:802-830](https://github.com/link-assistant/trader-bot/blob/6912b41/web/app.js#L802-L830)
- ❌ **AC-4** — Dashboards and alerting (Grafana/Alertmanager) are delivered.
  - Evidence: [docs/case-studies/issue-14/05-implementation-plan.md:84-90](https://github.com/link-assistant/trader-bot/blob/6912b41/docs/case-studies/issue-14/05-implementation-plan.md#L84-L90) marks these Phase 5 / planned.

## Evidence

### Code

- [src/monitoring/server.rs:117-139](https://github.com/link-assistant/trader-bot/blob/6912b41/src/monitoring/server.rs#L117-L139)
- [web/app.js:802-830](https://github.com/link-assistant/trader-bot/blob/6912b41/web/app.js#L802-L830)

### Tests / verification

- [health/metrics tests](https://github.com/link-assistant/trader-bot/blob/6912b41/src/monitoring/server.rs#L463-L500)

### Documents

- [03 §5](https://github.com/link-assistant/trader-bot/blob/6912b41/docs/case-studies/issue-14/03-research.md#L201-L230)
- [04 cross-cutting](https://github.com/link-assistant/trader-bot/blob/6912b41/docs/case-studies/issue-14/04-solutions.md#L263-L273)

## Dependencies

- **Depends on:** REQ-017, REQ-018, REQ-019
- **Blocks:** REQ-033

## History

| Date | Change | Decision / reference |
| --- | --- | --- |
| 2026-12-12 | Extracted from the issue title; not given its own R-number in 02-requirements.md. | DEC-012 |
| 2026-12-13 | Partial delivery recorded: health + metrics endpoints and panel; dashboards/alerts remain planned. | DEC-011 |

## Notes

This is the requirement most visibly missing from the original R1–R12 list. The title asks for it explicitly, yet 02-requirements.md never enumerates it; R10 ('each and all requirements') is therefore also affected.

## Open issues

- [OI-004](../open-issues.md#oi-004)

