---
id: REQ-018
title: Use prediction-market data from multiple venues worldwide
status: partial
kind: feature
priority: must
baseline_commit: 6912b41
last_reviewed: 2026-12-13
depends_on: []
blocks: ['REQ-003', 'REQ-005', 'REQ-013', 'REQ-024', 'REQ-033']
decisions: ['DEC-002', 'DEC-012']
open_issues: ['OI-001']
---

# REQ-018 — Use prediction-market data from multiple venues worldwide

**Status:** ◐ partial  
**Kind:** feature · **Priority:** must · **Baseline:** `6912b41` · **Last reviewed:** 2026-12-13

## Source

> … + prediction markets across the world.

Source: [issue #14](https://github.com/link-assistant/trader-bot/issues/14) · decomposition: [DEC-012](../decisions.md#dec-012).

## Acceptance criteria

- ✅ **AC-1** — At least one live prediction venue is integrated.
  - Evidence: [src/prediction/manifold.rs:1-80](https://github.com/link-assistant/trader-bot/blob/6912b41/src/prediction/manifold.rs#L1-L80), [src/main.rs:334-351](https://github.com/link-assistant/trader-bot/blob/6912b41/src/main.rs#L334-L351)
- ❌ **AC-2** — Multiple venues (e.g. Polymarket, Kalshi, Manifold, PredictIt) are integrated/aggregated.
  - Evidence: Polymarket/Kalshi providers are explicitly planned; only Manifold is live. [docs/case-studies/issue-14/05-implementation-plan.md:23-25](https://github.com/link-assistant/trader-bot/blob/6912b41/docs/case-studies/issue-14/05-implementation-plan.md#L23-L25)
- ❌ **AC-3** — Geographic/venue diversity is visible in the UI.
  - Evidence: No venue selector/aggregation UI; `--monitor-venue` is a single string.

## Evidence

### Code

- [src/prediction/mod.rs:1-27](https://github.com/link-assistant/trader-bot/blob/6912b41/src/prediction/mod.rs#L1-L27)
- [src/main.rs:333-374](https://github.com/link-assistant/trader-bot/blob/6912b41/src/main.rs#L333-L374)
- [src/prediction/manifold.rs:260-289](https://github.com/link-assistant/trader-bot/blob/6912b41/src/prediction/manifold.rs#L260-L289)

### Tests / verification

- [Manifold provider fixture tests](https://github.com/link-assistant/trader-bot/blob/6912b41/src/prediction/manifold.rs#L412-L492)

### Documents

- [02 §R5](https://github.com/link-assistant/trader-bot/blob/6912b41/docs/case-studies/issue-14/02-requirements.md#L61-L72)
- [03 venue research](https://github.com/link-assistant/trader-bot/blob/6912b41/docs/case-studies/issue-14/03-research.md#L60-L160)

## Dependencies

- **Depends on:** —
- **Blocks:** REQ-003, REQ-005, REQ-013, REQ-024, REQ-033

## History

| Date | Change | Decision / reference |
| --- | --- | --- |
| 2026-12-12 | Extracted from R5. | DEC-012 |
| 2026-12-12 | Manifold chosen as the first (and only) live venue; Polymarket/Kalshi deferred. | DEC-002 |

## Notes

Partial: the architecture is multi-venue-ready, but the runtime is single-venue.

## Open issues

- [OI-001](../open-issues.md#oi-001)

