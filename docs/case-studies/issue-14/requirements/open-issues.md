# Open issues, contradictions and risks

This register tracks everything that prevents a clean "delivered" status. It is
separate from the requirement files so that a requirement can be stable while
its open questions evolve.

Severity: **critical** (blocks closing the issue), **high** (major requirement
gap), **medium** (verification/ambiguity), **low** (housekeeping).

Status: `open`, `resolved`, `accepted-risk`, `deferred`.

---

## OI-001

**Severity:** high · **Status:** resolved (2026-12-13) · **Type:** coverage gap
**Affected:** [REQ-005](req/REQ-005-multi-venue.md), [REQ-018](req/REQ-018-worldwide-prediction-markets.md), [REQ-003](req/REQ-003-likely-ranges.md)

**Problem.** Only one live prediction venue is integrated (Manifold); Polymarket
and Kalshi are explicitly planned. R5 says "prediction markets across the
world", and R1's acceptance says "not a single source".

**Evidence.** `src/main.rs:333-374` (only `simulated` and `manifold`);
`05-implementation-plan.md:23-25` (Polymarket/Kalshi ⏳ planned);
`src/prediction/mod.rs` exports no Polymarket/Kalshi provider.

**Options.**

1. Implement one more venue (Polymarket or Kalshi) and a cross-venue
   `RangeAggregator`.
2. Keep one venue but explicitly descope "worldwide" with the issue author.
3. Reinterpret "not a single source" as "not a single market" (see OI-007).

**Recommendation.** Option 1. A second venue unlocks REQ-005, REQ-013
(history), and REQ-014 (time series) at once.

**Resolution.** Option 1 implemented (DEC-015): `PolymarketProvider`
(Gamma + Data APIs) is the second live venue and
`AggregatedPredictionProvider` fans out and merges. Kalshi remains
unimplemented and is noted as future work.

---

## OI-002

**Severity:** high · **Status:** resolved (2026-12-13) · **Type:** contradiction
**Affected:** [REQ-013](req/REQ-013-time-price-data.md), [REQ-014](req/REQ-014-min-max-at-time.md), [REQ-033](req/REQ-033-everything-done.md)

**Problem.** R4 asks to "draw line or likely range (min/max price **at time**)".
The implementation derives p10/p90 from the *current* distribution and draws
them as constant horizontal `PriceLine`s. There is no per-timestamp min/max.

**Evidence.** `web/app.js:554-583` (`createPriceLine`); `src/prediction/types.rs:367-372`
(current quantiles); `web/data/overview.json` contains a single `ranges` object
per symbol, while only `band_history` varies over time.

**Contradiction.** `05-implementation-plan.md:145-148` says "R1–R6 delivered",
and the PR body claims R4 delivered. The literal acceptance criterion is not met.

**Options.**

1. Build per-time p10/p90 from `band_history` and draw two line series (or a
   custom band series).
2. Consume venue-provided probability/price history (Polymarket/Kalshi) and
   derive the band from its buckets.
3. Descope "at time" to "current distribution" with explicit sign-off (DEC-007).

**Recommendation.** Option 1 as a short fix, option 2 for the real requirement.
Do not keep calling R4 delivered in the meantime.

**Resolution.** Both options 1 and 2 implemented (DEC-018, DEC-015): the chart
draws per-timestamp p10/p50/p90 `LineSeries` from `band_history`, and venue-
provided history (Polymarket Data API, Manifold oracle series) is consumed via
`market_history` and exposed at `/api/v1/venue-history`.

---

## OI-003

**Severity:** medium · **Status:** resolved (2026-12-13) · **Type:** ambiguity / gap
**Affected:** [REQ-017](req/REQ-017-realtime-exchange-data.md), [REQ-005](req/REQ-005-multi-venue.md)

**Problem.** The page opens real-time public WebSockets for four exchanges, but
those prices feed only the streams side panel. The price chart still polls the
REST overview every 5 s. R5 says the **custom view** should use real-time data
from crypto exchanges.

**Evidence.** `web/streams.js` (feeds); `web/app.js:10` imports `StreamsPanel`;
`web/app.js:16-18` sets `POLL_MS = 5000`; the chart series is built from
`data.history` in `web/app.js:436-483`.

**Options.**

1. Merge stream ticks into the chart series (with bucketing and reconnect
   handling).
2. Decide that the streams panel satisfies "the view uses real-time data" and
   record it as `accepted-risk`.
3. Make the backend push ticks over WebSocket/SSE (larger change).

**Recommendation.** Option 1 or a written decision; today the chart is not
real-time.

**Resolution.** Option 1 implemented (DEC-017): `StreamManager` elects the
highest-priority live venue and reports throttled ticks via `onPrice`, which
the chart renders as a live price overlay (non-demo mode only). The REST poll
remains the historical backbone.

---

## OI-004

**Severity:** high · **Status:** resolved (2026-12-13) · **Type:** coverage gap
**Affected:** [REQ-024](req/REQ-024-more-monitoring-systems.md), [REQ-028](req/REQ-028-list-all-requirements.md), [REQ-033](req/REQ-033-everything-done.md)

**Problem.** The issue **title** asks to "also add more monitoring systems", but
the R1–R12 list has no requirement for it. It survives only as a cross-cutting
section in `04-solutions.md` and as Phase 5. Delivered: `/health`, `/metrics`,
and a health panel. Not delivered: Grafana dashboards, Prometheus scrape
config, Alertmanager rules, JSON tracing spans.

**Evidence.** `02-requirements.md` (no R for the title clause);
`04-solutions.md:263-273`; `05-implementation-plan.md:84-90` (Phase 5 planned);
`src/monitoring/server.rs:117-139` (health/metrics only).

**Options.**

1. Deliver the Phase 5 dashboards/alerts and mark REQ-024 delivered.
2. Explicitly descope to "health + metrics endpoints" with the author.

**Recommendation.** At minimum, add the documented `docs/monitoring/` artifacts;
they are small and make the title requirement real.

**Resolution.** Option 1 implemented (DEC-019): `docs/monitoring/` now contains
the Prometheus scrape config, Alertmanager rules, Grafana dashboard JSON, and a
metrics README. JSON tracing spans remain unimplemented (tracing JSON output
already exists via the tracing subscriber).

---

## OI-005

**Severity:** high · **Status:** resolved (2026-12-13, scoped) · **Type:** scope gap
**Affected:** [REQ-019](req/REQ-019-bot-monitoring-view.md), [REQ-020](req/REQ-020-order-status-lifecycle.md), [REQ-021](req/REQ-021-fills.md), [REQ-023](req/REQ-023-wallet-positions-decisions.md)

**Problem.** The bot panel runs the real `BalancerEngine` but against a private
simulated `monitor_account`, not the bot's configured accounts/exchange. It
therefore demonstrates the view; it does not monitor the user's bot.

**Evidence.** `src/main.rs:382-398` creates `monitor_account`; `src/main.rs:489-491`
calls `with_trading("monitor_account", …)`; monitor mode never loads the normal
config/accounts.

**Options.**

1. Wire monitor mode to the configured bot accounts (needs live adapter work).
2. Add a `--monitor-account <id>` / config path so users can point it at real
   accounts where an adapter exists.
3. Accept the simulated-account scope in writing.

**Recommendation.** Option 2 is a small step; option 1 closes REQ-019.

**Resolution.** Option 2 implemented and extended (DEC-016): monitor mode loads
the config, `--monitor-account` selects the account, and the panel trades the
configured account's own `desired_allocation`. Option 1 is **not** possible in
this crate: every exchange adapter (`BinanceAdapter`, `InteractiveBrokersAdapter`,
`TBankAdapter`) is an explicit placeholder and `run_with_config` does not wire
them either. Live-adapter work is future work outside issue #14's scope; the
simulated-exchange limitation is recorded in DEC-016 and REQ-019's notes.

---

## OI-006

**Severity:** critical · **Status:** resolved (2026-12-13) · **Type:** contradiction
**Affected:** [REQ-033](req/REQ-033-everything-done.md), [REQ-028](req/REQ-028-list-all-requirements.md)

**Problem.** The PR body and `05-implementation-plan.md` claim R1–R6 (and later
all 12 requirements) are delivered, while eight feature requirements are
partial. PR #15 was merged and issue #14 remains open.

**Evidence.** PR body section "Delivers …"; `05-implementation-plan.md:138-156`;
issue #14 state `open`; the partial table in [status.md](status.md).

**Contradiction.** "Everything is totally done" cannot coexist with "Polymarket/
Kalshi planned", "min/max at time" not implemented, and "monitoring view of our
bot" running on a synthetic account.

**Resolution.** Keep the issue open; change the claim to the first-slice
wording (DEC-011); close the partials or descope them explicitly.

**Resolution (2026-12-13).** All nine partials are delivered in PR #16 (DEC-015
…DEC-019); `05-implementation-plan.md` is updated to match reality; PR #16
switches to `Closes #14` with an honest body (DEC-020). The contradiction is
closed by delivery, not by wording.

---

## OI-007

**Severity:** high · **Status:** resolved (2026-12-13) · **Type:** ambiguity / contradiction
**Affected:** [REQ-005](req/REQ-005-multi-venue.md), [REQ-018](req/REQ-018-worldwide-prediction-markets.md), [REQ-028](req/REQ-028-list-all-requirements.md)

**Problem.** R1 AC2 says "derived from **one or more** prediction-market venues,
**not a single source**". "One or more" allows one; "not a single source"
requires at least two. The two clauses cannot both be literal.

**Evidence.** `02-requirements.md:14-19`.

**Options.** Market-level reading vs venue-level reading (see DEC-014).

**Recommendation.** Adopt the venue-level reading because R5 separately says
"prediction markets across the world"; record the decision and update the
criterion wording.

**Resolution.** Venue-level reading ratified (DEC-014) and implemented
(DEC-015): two live venues (Manifold, Polymarket) plus an aggregator that
merges their probabilities. The requirement is satisfied by code, so the
ambiguity no longer affects any status.

---

## OI-008

**Severity:** medium · **Status:** open · **Type:** verification gap
**Affected:** [REQ-006](req/REQ-006-horizontal-stripes.md), [REQ-007](req/REQ-007-blue-stripes.md), [REQ-008](req/REQ-008-opacity-likelihood.md), [REQ-010](req/REQ-010-dashed-continuation.md), [REQ-011](req/REQ-011-projection-direction.md)

**Problem.** The browser smoke test asserts a canvas exists, the header renders,
there are no page errors, and the first/last price point is in the viewport. It
does **not** assert that stripes are horizontal, blue, or opacity-ordered, nor
that the projection is dashed and points at the most likely band. Visual
acceptance criteria are therefore unguarded.

**Evidence.** `scripts/browser-smoke.mjs:141-190`; `web/app.js:389-409`
(shader), `:378-387` (dashed series), `:499-514` (projection).

**Options.**

1. Add unit tests for pure helpers: band→cell mapping, alpha ramp, projection
   target.
2. Screenshot/pixel assertion (fragile, but possible for colour/horizontal
   bands).
3. Expose debug hooks describing stripe count/alpha and projection endpoints,
   and assert them in the smoke test.

**Recommendation.** Options 1 + 3; they are cheap and directly tie CI to the
acceptance criteria.

---

## OI-009

**Severity:** medium · **Status:** resolved (2026-12-13) · **Type:** documentation drift
**Affected:** [REQ-013](req/REQ-013-time-price-data.md), [REQ-014](req/REQ-014-min-max-at-time.md), [REQ-024](req/REQ-024-more-monitoring-systems.md), [REQ-033](req/REQ-033-everything-done.md)

**Problem.** The case-study docs contain stale or contradictory status claims:

- `05-implementation-plan.md:13` still says step 1.1 was "adapted:
  `LikelihoodBand` instead of range buckets", but `RangeDistribution` was
  implemented later (DEC-004).
- `05-implementation-plan.md:145` says "R1–R6 delivered", including R4 which is
  partial.
- `README.md` says "remaining phases … stay planned" while the PR body says the
  slice delivers R1–R6.
- `02-requirements.md` marks R8–R11 delivered inside the requirement text, which
  is fine, but has no status field for R1–R7.

**Recommendation.** Treat this register as the status source; add a short
"status lives here" note to `README.md`, and update the stale lines in
`05-implementation-plan.md` at the next docs PR.

**Resolution.** Done: `05-implementation-plan.md` now attributes R1–R6 to PR
#15, lists PR #16's gap closures, and corrects the step 1.1 note; the root
`README.md` documents the delivered venues and flags; `02-requirements.md`
carries a tracking note pointing at this register as authoritative.

---

## OI-010

**Severity:** low · **Status:** open · **Type:** data-quality
**Affected:** [REQ-014](req/REQ-014-min-max-at-time.md)

**Problem.** p10/p90 are quantiles of the raw strike survival samples, while the
buckets shown in the UI are separately normalized masses. With a sparse strike
ladder the percentile can jump between strikes and disagree with the visible
bucket peak. The payload does not expose the percentile computation method.

**Evidence.** `src/prediction/types.rs:367-372` (quantile over `strikes`,`probs`);
`:359-365` (bucket normalization); `web/data/overview.json` `ranges`.

**Recommendation.** Either blend/quantize percentiles from the bucket CDF (so
chart and numbers agree) or document that percentiles are strike-survival
estimates. Add a test asserting percentile/bucket consistency for a known ladder.

---

## OI-011

**Severity:** low · **Status:** open · **Type:** unverifiable process constraint
**Affected:** [REQ-032](req/REQ-032-single-session.md)

**Problem.** "Single working session" cannot be verified from repository data.
The PR timeline spans 2026-12-11 → 2026-12-13 with several review-response
rounds.

**Recommendation.** Mark `unverifiable` and do not gate completion on it. If the
constraint matters, replace it with an observable proxy (e.g. "one PR, no
follow-up feature PR before merge").

---

## OI-012

**Severity:** low · **Status:** open · **Type:** interpretation
**Affected:** [REQ-016](req/REQ-016-react.md)

**Problem.** The plan (`04-solutions.md` §S7) called for Vite + React +
TypeScript. The implementation uses React 18 UMD + htm tagged templates, no
build step. It is a React app, but not the planned stack.

**Evidence.** `04-solutions.md:245-260`; `web/index.html:9-21`;
`web/app.js:13-14`.

**Recommendation.** Keep the no-build choice (it is a reasonable constraint),
but record it as DEC-008 and update `04-solutions.md` so the plan and the code
agree.
