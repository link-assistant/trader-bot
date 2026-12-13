---
id: REQ-013
title: Consume prediction-market data carrying both time and price
status: delivered
kind: feature
priority: must
baseline_commit: 6912b41
last_reviewed: 2026-12-13
depends_on: ['REQ-018']
blocks: ['REQ-014', 'REQ-033']
decisions: ['DEC-004', 'DEC-015', 'DEC-012']
open_issues: ['OI-002']
---

# REQ-013 — Consume prediction-market data carrying both time and price

**Status:** ✅ delivered  
**Kind:** feature · **Priority:** must · **Baseline:** `6912b41` · **Last reviewed:** 2026-12-13

## Source

> As most prediction market contain data on both time and price …

Source: [issue #14](https://github.com/link-assistant/trader-bot/issues/14) · decomposition: [DEC-012](../decisions.md#dec-012).

## Acceptance criteria

- ✅ **AC-1** — Each prediction snapshot carries a capture time and a strike/oracle price.
  - Evidence: [src/prediction/types.rs:98-130](https://github.com/link-assistant/trader-bot/blob/6912b41/src/prediction/types.rs#L98-L130), provider provenance at [src/prediction/types.rs:123](https://github.com/link-assistant/trader-bot/blob/fdcf629/src/prediction/types.rs#L123)
- ✅ **AC-2** — The system stores a time series of snapshots and uses it to build per-time stripe columns.
  - Evidence: [src/monitoring/state.rs:314-347](https://github.com/link-assistant/trader-bot/blob/6912b41/src/monitoring/state.rs#L314-L347), [web/app.js:456-497](https://github.com/link-assistant/trader-bot/blob/6912b41/web/app.js#L456-L497)
- ✅ **AC-3** — Venue-provided price history / buckets / candles are consumed.
  - Evidence: `market_history` trait default at [src/prediction/provider.rs:107-110](https://github.com/link-assistant/trader-bot/blob/fdcf629/src/prediction/provider.rs#L107-L110); Polymarket Data API history at [src/prediction/polymarket.rs:350-361](https://github.com/link-assistant/trader-bot/blob/fdcf629/src/prediction/polymarket.rs#L350-L361); Manifold oracle price series at [src/prediction/manifold.rs:371-380](https://github.com/link-assistant/trader-bot/blob/fdcf629/src/prediction/manifold.rs#L371-L380); runner records it per symbol at [src/monitoring/runner.rs:467-500](https://github.com/link-assistant/trader-bot/blob/fdcf629/src/monitoring/runner.rs#L467-L500); exposed via `/api/v1/venue-history` at [src/monitoring/server.rs:325-330](https://github.com/link-assistant/trader-bot/blob/fdcf629/src/monitoring/server.rs#L325-L330). Verified live: Polymarket venue served 1000 capped, deduped history points tagged `POLYMARKET`.

## Evidence

### Code

- [src/prediction/types.rs:133-143 (`VenuePricePoint`)](https://github.com/link-assistant/trader-bot/blob/fdcf629/src/prediction/types.rs#L133-L143)
- [src/prediction/polymarket.rs:350-361](https://github.com/link-assistant/trader-bot/blob/fdcf629/src/prediction/polymarket.rs#L350-L361)
- [src/monitoring/state.rs:566-588 (`record_venue_history`, dedup + 1000-point cap)](https://github.com/link-assistant/trader-bot/blob/fdcf629/src/monitoring/state.rs#L566-L588)

### Tests / verification

- [market_history_resolves_slug_to_token_history](https://github.com/link-assistant/trader-bot/blob/fdcf629/src/prediction/polymarket.rs#L517-L569)
- [aggregate market_history skips history-less venues](https://github.com/link-assistant/trader-bot/blob/fdcf629/src/prediction/aggregate.rs#L400-L417)
- Live smoke: `--monitor-venue polymarket` served `venue_history: {BTC-USD: 1000 points}` (2026-12-13).

### Documents

- [02 §R4](https://github.com/link-assistant/trader-bot/blob/6912b41/docs/case-studies/issue-14/02-requirements.md#L48-L59)
- [DEC-015](../decisions.md#dec-015)

## Dependencies

- **Depends on:** REQ-018
- **Blocks:** REQ-014, REQ-033

## History

| Date | Change | Decision / reference |
| --- | --- | --- |
| 2026-12-12 | Extracted from R4. | DEC-012 |
| 2026-12-13 | Acceptance narrowed in practice to locally captured snapshot history; venue history endpoints were not implemented. Tracked as an unresolved interpretation. | DEC-007 |
| 2026-12-13 | Delivered: `market_history` added to the provider trait; Polymarket Data API and Manifold oracle series consume venue-provided time+price data; runner stores it (deduped, capped) and the API exposes it. | DEC-015 |

## Notes

Both interpretations now hold: the locally polled snapshot series (AC-2) and
the venues' own historical price data (AC-3) are consumed. Manifold has no
per-market price history endpoint, so its oracle price series is the venue's
closest equivalent; Polymarket provides true 60-second bucket history.

## Open issues

- [OI-002](../open-issues.md#oi-002) — resolved

