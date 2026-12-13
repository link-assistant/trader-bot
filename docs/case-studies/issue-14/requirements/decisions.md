# Decision log

Every requirement change or interpretation decision gets a stable `DEC-*` ID.
The log is append-only: to change a decision, add a new one and mark the old one
`superseded by DEC-xxx`. Requirement history tables reference these IDs.

Status values: `accepted` (ratified), `proposed` (in use but not ratified),
`superseded`, `rejected`.

---

## DEC-001

**Status:** accepted · **Date:** 2026-12-12 · **Requirements:** REQ-015, REQ-010, REQ-030

**Context.** The issue asks for a custom TradingView view. The commercial
TradingView Advanced Charts library requires a license and a custom datafeed.

**Decision.** Use TradingView's open-source **Lightweight Charts 5.4** with the
official heatmap, series-markers, and line-series APIs. Do not use Advanced
Charts or iframe widgets.

**Alternatives.** Advanced Charts (rejected: license/cost); embedded widgets
(rejected: cannot render custom stripes/projections); third-party React wrappers
(rejected: stale or unnecessary).

**Consequences.** Apache-2.0, no datafeed license; custom overlays are possible;
some Advanced Charts features are unavailable.

**References.** `04-solutions.md` §S7; `web/index.html:22-33`; `web/app.js:1-9`.

---

## DEC-002

**Status:** accepted · **Date:** 2026-12-12 · **Requirements:** REQ-003, REQ-018, REQ-005

**Context.** R5 asks for prediction markets "across the world". Integrating
several venues at once is a large scope.

**Decision.** Ship **Manifold** as the first and only live venue (batched
probabilities, no auth), keep the trait provider-shaped, and defer
Polymarket/Kalshi to a later phase. The simulated provider remains the default.

**Alternatives.** Polymarket first (heavier: Gamma + CLOB + Data APIs, auth
considerations); Kalshi first (REST/WS/FIX, account requirements); all venues
at once (scope risk).

**Consequences.** REQ-018 and REQ-005 stay **partial**. The claim "prediction
markets across the world" must not be presented as delivered.

**References.** `src/main.rs:333-374`; `src/prediction/manifold.rs`;
`05-implementation-plan.md:23-25`; PR body.

---

## DEC-003

**Status:** accepted · **Date:** 2026-12-12 · **Requirements:** REQ-002, REQ-004

**Context.** The monitor must run offline and deterministically in CI, but the
first review found the simulated price feed was static.

**Decision.** Default to the **simulated venue** with a mean-reverting price
model and jittering simulated probabilities; advance the exchange on every
refresh. Live data is opt-in (`--monitor-venue manifold`,
`--monitor-live-prices`).

**Consequences.** The default demo moves and is deterministic enough for tests;
the default is not real market data.

**References.** `src/main.rs:353-398`; `src/monitoring/runner.rs:239-260`;
`src/prediction/simulated.rs`.

---

## DEC-004

**Status:** accepted · **Date:** 2026-12-12 · **Requirements:** REQ-003, REQ-006, REQ-008, REQ-011, REQ-012

**Context.** The first implementation modelled likelihood as a ±5% price window
around the current price (`LikelihoodBand`), which produced a single band for
binary "above $X" markets. Review item 7 showed this did not represent a price
distribution.

**Decision.** Replace the window model with a **strike-survival
`RangeDistribution`**: treat "P(price > strike)" samples as survival-function
points, difference consecutive strikes into bucket masses, extrapolate the
tails, and derive p10/q1/q3/p90. Resample band history onto a shared price grid
for uniform heatmap cells, and densify columns on the price time grid.

**Consequences.** Binary markets now contribute mass across the range; the
stripes have a peak-to-tail gradient. Implementation status row 1.1 in
`05-implementation-plan.md` still says "adapted: LikelihoodBand instead of range
buckets", which is stale relative to this decision.

**References.** `src/prediction/types.rs:200-477`; commit `4da27ff`; review
comment `7648779094` item 7; review-response comment item 7.

---

## DEC-005

**Status:** accepted · **Date:** 2026-12-12 · **Requirements:** REQ-019, REQ-020, REQ-021, REQ-023

**Context.** R6 asks for a view of "our trading bot solution". Wiring the real
configured accounts requires the live exchange adapter, which is still a TODO.

**Decision.** Monitor mode creates its own simulated exchange and
`monitor_account` and runs the real `BalancerEngine` against it. The view is a
working demonstration of the bot's wallet/positions/orders/fills; it is **not**
connected to the user's configured bot.

**Consequences.** The bot panels are real code over a simulated account.
REQ-019 and REQ-023 stay partial; REQ-020/021/022 are delivered for the
simulated path. This limitation must be stated wherever R6 is claimed delivered.

**References.** `src/main.rs:382-398, 489-491`; `src/monitoring/runner.rs:491-567`;
review-response comment item 5.

---

## DEC-006

**Status:** accepted · **Date:** 2026-12-12 · **Requirements:** REQ-017, REQ-024, REQ-002

**Context.** The page should show real-time exchange data. The chart data model
is a polled REST snapshot; the browser can also open public WebSockets directly.

**Decision.** Add direct browser WebSocket feeds (Binance, Kraken, Coinbase,
Bitfinex) as a **separate streams panel**, and keep the chart on the REST
overview poll (5 s frontend). The backend can optionally use Binance REST
tickers for the chart (`--monitor-live-prices`).

**Alternatives.** Route WebSocket ticks into the chart series (more work:
merge with historical data, reconnect/backfill semantics); use a backend
WebSocket relay (more infrastructure).

**Consequences.** The page displays real-time data, but the chart itself is not
driven by it. REQ-017 is partial until this is either implemented or explicitly
accepted as satisfying "the view uses real-time data".

**References.** commit `5d5e3ae`; `web/streams.js`; `web/app.js:16-18`;
`src/main.rs:493-495`.

---

## DEC-007

**Status:** proposed (not ratified) · **Date:** 2026-12-13 · **Requirements:** REQ-013, REQ-014, REQ-033

**Context.** R4 says "draw line or likely range (**min/max price at time**)".
The implementation computes percentiles from the *current* distribution and
draws them as constant horizontal `PriceLine`s across the whole chart. There is
no per-time min/max series. The PR nevertheless claims R4 delivered.

**Decision as implemented.** Treat current p10/p90 as the "likely range"
overlay. This is what the code does today.

**Why it is not ratified.** It does not satisfy the literal "at time" clause.
It should either be accepted as a deliberate simplification by the issue author
or replaced by a time-varying band. It is logged as
[OI-002](open-issues.md#oi-002) and [OI-010](open-issues.md#oi-010).

**Options.**

1. Build p10/p90 per timestamp from `band_history` and draw two line series (or
   a custom band series).
2. Consume venue-provided probability history (see DEC-004 / REQ-013) and use
   its time+price buckets.
3. Formally descope "at time" to "current distribution" with the author's
   sign-off.

**Consequences.** Until resolved, REQ-014 is partial and REQ-033 missing.

**References.** `web/app.js:554-583`; `src/prediction/types.rs:367-372`;
`05-implementation-plan.md:145-148`; `02-requirements.md:48-59`.

---

## DEC-008

**Status:** accepted · **Date:** 2026-12-12 · **Requirements:** REQ-016, REQ-006, REQ-001

**Context.** The plan in `04-solutions.md` called for a Vite + React + TypeScript
build. The implementation wanted no build step so the Rust crate stays
independent and the demo deploys as static files.

**Decision.** Use **React 18 UMD + htm tagged templates** with classic script
tags and an import map for Lightweight Charts, instead of JSX/Vite.

**Consequences.** No npm build, simple Pages deployment, browser-native ESM.
Trade-off: no TypeScript/JSX, no JSX tooling, and React is loaded from unpkg
(a third-party CDN) at runtime.

**References.** `web/index.html:9-33`; `web/app.js:13-14`; commit `961988c`.

---

## DEC-009

**Status:** accepted · **Date:** 2026-12-12 · **Requirements:** REQ-004, REQ-031

**Context.** The first `--monitor-export` used `Utc::now()`, so the "committed
demo" was not reproducible.

**Decision.** Use a fixed reference time (`2026-12-12T12:00:00Z`) and
deterministic serialization (`BTreeMap`, sorted data) for exports. The committed
`web/data/overview.json` is compared byte-for-byte against regeneration in a
test.

**Consequences.** The demo is reproducible; live-mode timestamps are unrelated
to the export.

**References.** `src/monitoring/demo.rs:200`; commit `f250527`;
`committed_demo_file_matches_generator` test.

---

## DEC-010

**Status:** accepted · **Date:** 2026-12-12 · **Requirements:** REQ-015, REQ-031

**Context.** The dependency graph (`axum`, `tokio`) requires Rust newer than the
declared 1.70 MSRV.

**Decision.** Raise the declared MSRV and README badge to **1.85**, and add a CI
job that runs `cargo check --locked` on 1.85.0.

**Consequences.** Users on older toolchains cannot build; CI enforces the claim.

**References.** `Cargo.toml`; PR response item 14; `release.yml` MSRV job.

---

## DEC-011

**Status:** accepted · **Date:** 2026-12-13 · **Requirements:** REQ-024, REQ-032, REQ-033, REQ-031

**Context.** The issue asked for "everything … totally done" in one PR. The
delivered PR is explicitly a "first implementation slice" with remaining phases
(Polymarket/Kalshi, WebSocket chart streaming, Binance adapter, Grafana) planned.

**Decision.** Scope the merged PR to the case study + the working monitoring
slice, reference the issue with `Refs #14`, and keep the issue open. Do not
claim full delivery.

**Consequences.** REQ-033 stays missing; REQ-032 is unverifiable; the PR body's
earlier "R1–R6 delivered" language is inconsistent with this decision and must
be read as "first slice delivered".

**References.** PR body (`Refs #14`); `05-implementation-plan.md:7-25`;
issue #14 remains open.

---

## DEC-012

**Status:** accepted · **Date:** 2026-12-13 · **Requirements:** all

**Context.** The original list (`R1–R12`) was not granular enough to verify
delivery: R1 was an umbrella, R6 ended in "and so on", and the issue-title
monitoring clause was absent.

**Decision.** Decompose the issue into 33 atomic requirements (`REQ-001`…
`REQ-033`) with per-requirement acceptance criteria, evidence, dependencies,
history, and open issues. Keep `02-requirements.md` as a narrative summary and
point it at this register.

**Consequences.** The register is now the tracking source of truth. Every change
to a requirement must add a history row and reference a decision.

**References.** this directory; `02-requirements.md`.

---

## DEC-013

**Status:** accepted · **Date:** 2026-12-13 · **Requirements:** REQ-031, REQ-033

**Context.** The PR body originally said `Closes #14`, which would close the
issue while several requirements were partial.

**Decision.** Use `Refs #14` and leave the issue open until the partials are
delivered or explicitly descoped.

**Consequences.** Issue #14 is still open; this is intentional and correct.

**References.** PR body; issue state.

---

## DEC-014

**Status:** proposed (unresolved) · **Date:** 2026-12-13 · **Requirements:** REQ-005, REQ-018, REQ-028

**Context.** `02-requirements.md` R1 AC2 says "derived from **one or more**
prediction-market venues, **not a single source**". These two clauses conflict:
"one or more" permits one, "not a single source" requires at least two.

**Decision pending.** Two readings:

1. **Market-level:** multiple markets from one venue (the simulated strike
   ladder, or multiple Manifold slugs) satisfy "not a single source". Then
   REQ-005 could be delivered.
2. **Venue-level:** at least two venues are required. Then REQ-005 and REQ-018
   are partial/missing.

**Current implementation** is market-level within one venue. This register
takes the conservative reading (venue-level) because R5 separately says
"prediction markets across the world".

**Consequences.** The status of REQ-005 hinges on this decision. Recorded as
[OI-007](open-issues.md#oi-007); do not silently resolve it in prose.

**References.** `02-requirements.md:14-19`; `src/main.rs:333-374`.
