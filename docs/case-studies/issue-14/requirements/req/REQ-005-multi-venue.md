---
id: REQ-005
title: Derive ranges from more than one prediction-market source
status: partial
kind: feature
priority: must
baseline_commit: 6912b41
last_reviewed: 2026-12-13
depends_on: ['REQ-003', 'REQ-018']
blocks: ['REQ-033']
decisions: ['DEC-002', 'DEC-014']
open_issues: ['OI-001', 'OI-007']
---

# REQ-005 — Derive ranges from more than one prediction-market source

**Status:** ◐ partial  
**Kind:** feature · **Priority:** must · **Baseline:** `6912b41` · **Last reviewed:** 2026-12-13

## Source

> … according to prediction markets … (02 §R1: 'one or more prediction-market venues, not a single source')

Source: [issue #14](https://github.com/link-assistant/trader-bot/issues/14) · decomposition: [DEC-012](../decisions.md#dec-012).

## Acceptance criteria

- ✅ **AC-1** — The provider abstraction can hold multiple venues.
  - Evidence: [src/prediction/provider.rs:1-80](https://github.com/link-assistant/trader-bot/blob/6912b41/src/prediction/provider.rs#L1-L80), [src/prediction/mod.rs:1-27](https://github.com/link-assistant/trader-bot/blob/6912b41/src/prediction/mod.rs#L1-L27)
- ❌ **AC-2** — More than one live venue is implemented and selectable at runtime.
  - Evidence: Only `simulated` and `manifold` exist; Polymarket/Kalshi are marked planned in [docs/case-studies/issue-14/05-implementation-plan.md:23-25](https://github.com/link-assistant/trader-bot/blob/6912b41/docs/case-studies/issue-14/05-implementation-plan.md#L23-L25)
- ❌ **AC-3** — Probabilities from multiple venues are merged into one range (cross-venue aggregation).
  - Evidence: No aggregator exists; `refresh_bands_and_ranges` uses whatever single provider is running ([src/monitoring/runner.rs:472-489](https://github.com/link-assistant/trader-bot/blob/6912b41/src/monitoring/runner.rs#L472-L489)).

## Evidence

### Code

- [src/prediction/mod.rs:1-27](https://github.com/link-assistant/trader-bot/blob/6912b41/src/prediction/mod.rs#L1-L27)
- [src/main.rs:333-374](https://github.com/link-assistant/trader-bot/blob/6912b41/src/main.rs#L333-L374)

### Tests / verification

- [Manifold provider tests (single venue)](https://github.com/link-assistant/trader-bot/blob/6912b41/src/prediction/manifold.rs#L412-L492)

### Documents

- [02 §R1 AC2](https://github.com/link-assistant/trader-bot/blob/6912b41/docs/case-studies/issue-14/02-requirements.md#L14-L19)
- [05: Polymarket/Kalshi planned](https://github.com/link-assistant/trader-bot/blob/6912b41/docs/case-studies/issue-14/05-implementation-plan.md#L23-L25)

## Dependencies

- **Depends on:** REQ-003, REQ-018
- **Blocks:** REQ-033

## History

| Date | Change | Decision / reference |
| --- | --- | --- |
| 2026-12-12 | Extracted from R1's 'not a single source'. | DEC-012 |
| 2026-12-13 | Ownership/interpretation unresolved: 'one or more' vs 'not a single source' is internally contradictory. | DEC-014 |

## Notes

If 'not a single source' is read as 'not a single market', the simulated strike ladder satisfies it. If it is read as 'multiple venues', it is missing. Recorded as OI-007 rather than silently choosing.

## Open issues

- [OI-001](../open-issues.md#oi-001)
- [OI-007](../open-issues.md#oi-007)

