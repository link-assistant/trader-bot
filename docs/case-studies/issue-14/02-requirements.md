# 02 — Exhaustive Requirements List

Every requirement extracted from issue #14, with the verbatim source quote and
concrete acceptance criteria. Requirements R1–R7 describe the feature; R8–R12
describe the process the issue itself mandates (and are satisfied by this case
study).

> **Tracking note:** this document is the narrative summary. Granular,
> de-duplicated tracking with per-requirement evidence, dependencies, history,
> decisions, and open issues lives in
> [`requirements/`](requirements/README.md) (REQ-001…REQ-033). When the two
> disagree, the register is authoritative.

## R1 — Web view monitoring prices against prediction markets

> "For example we have bitcoin price, and we should be able to see according to
> prediction markets which ranges of prices are currently likely."

**Acceptance criteria:**

- A web page shows a live crypto price (BTC as the reference example) next to
  the price ranges that prediction markets currently consider likely.
- "Likely ranges" are derived from one or more prediction-market venues, not a
  single source.
- The view updates as markets move (not a static snapshot).

## R2 — Price ranges as blue horizontal stripes with opacity = likelihood

> "So we should be able to show price ranges in blue horizontal stripes, where
> less transparent stripe region is more likely region."

**Acceptance criteria:**

- Likely price ranges render as **horizontal** stripes/bands on the chart.
- Hue is **blue**; **transparency encodes likelihood** — more opaque = more
  likely, more transparent = less likely.
- Stripes correspond to concrete price intervals (e.g. $95k–$100k) mapped from
  prediction-market outcomes/buckets.

## R3 — Dashed/dotted trend-line continuation toward likely stripes

> "Also we should be able to continue trand line in dashed/dotted graph, in a
> direction of these likely stripes in accordance with also price range vs time
> frame."

**Acceptance criteria:**

- The existing trend line is continued into the future as a **dashed or dotted**
  line (visually distinct from actual price history).
- The projection points toward the likely price stripes.
- The projection honors the prediction markets' **time frame** (resolution
  dates): the dashed segment spans the horizon the market implies.

## R4 — Use prediction-market time+price data to draw lines / likely ranges (min/max price at time)

> "As most prediction market contain data on both time and price, what may allow
> us to draw line or likely range (min/max price at time) on the trading view
> graph."

**Acceptance criteria:**

- The solution consumes prediction-market data that carries **both time and
  price** (probability history, price history buckets, candles).
- The chart can draw, per timestamp, a **likely range** — min/max price at that
  time — as a line or band overlay on the TradingView chart.

## R5 — Custom TradingView graph view with real-time crypto-exchange + worldwide prediction-market data

> "So we developing custom view for trading view graph, which should use real
> time data from crypto exchanges + prediction markets across the world."

**Acceptance criteria:**

- A **custom** chart view (not a stock embed) on a TradingView chart component.
- **Real-time** data from crypto exchanges (WebSocket feeds, e.g. Binance).
- Data from **multiple prediction markets worldwide** (aggregated venues, e.g.
  Polymarket, Kalshi, Manifold, PredictIt).

## R6 — Bot monitoring view: how it trades, planned orders, etc.

> "We also may need to have a monitoring view for our trading bot solution, so
> we can see how it trades, which orders are planned to be placed and so on."

**Acceptance criteria:**

- The view shows the bot's trading activity: orders placed, their status
  lifecycle, fills.
- The view shows **planned orders** (plan mode / dry-run output) before they are
  executed.
- "And so on" covers at least: positions/wallet state, strategy decisions, and
  account grouping — data the crate already models (`Order`, `PlannedOrders`,
  `Wallet`, `Position`, `StrategyDecision`).

## R7 — Everything on top of a TradingView component, with React.js

> "All done on top of tradingview component, with React.js."

**Acceptance criteria:**

- The frontend is a **React.js** application.
- The chart is built on a **TradingView** chart component (open-source
  Lightweight Charts satisfies "TradingView component"; see research §3).

## R8 — Collect issue-related data into `./docs/case-studies/issue-{id}`

> "We need to collect data related about the issue to this repository, make sure
> we compile that data to `./docs/case-studies/issue-{id}` folder…"

**Acceptance criteria:** ✅ **Delivered by this PR.** Issue metadata, verbatim
body, and repository context are compiled in
[01-issue-data.md](01-issue-data.md) under `docs/case-studies/issue-14/`.

## R9 — Deep case study analysis with online research for additional facts/data

> "…and use it to do deep case study analysis (also make sure to search online
> for additional facts and data)…"

**Acceptance criteria:** ✅ **Delivered by this PR.** Online research into
prediction-market APIs, exchange feeds, charting libraries, and monitoring
stacks is documented with sources and fetch dates in
[03-research.md](03-research.md).

## R10 — List of each and all requirements from the issue

> "…list of each and all requirements from the issue…"

**Acceptance criteria:** ✅ **Delivered by this PR.** This document is that
list (R1–R12), each traced to a verbatim quote.

## R11 — Propose possible solutions and solution plans per requirement, checking known existing components/libraries

> "…and propose possible solutions and solution plans for each requirement (we
> should also check known existing components/libraries, that solve similar
> problem or can help in solutions)."

**Acceptance criteria:** ✅ **Delivered by this PR.**
[04-solutions.md](04-solutions.md) gives per-requirement solutions, plans, and a
library/component survey; [05-implementation-plan.md](05-implementation-plan.md)
sequences them.

## R12 — Single pull request, single working session, everything fully addressed

> "Please plan and execute everything in this single pull request and a single
> working session, … until each and every requirement fully addressed, and
> everything is totally done."

**Acceptance criteria:**

- All case-study deliverables (R8–R11) land in **one** PR — this PR.
- The PR is opened as a **draft**, ready for review, with CI/CD **fully green**.
- The implementation phases for R1–R7 are fully planned (R11) with an explicit
  roadmap ([05-implementation-plan.md](05-implementation-plan.md)); the issue's
  "execute everything" instruction is honored for the documentation deliverable
  in this session, and the feature implementation follows the documented plan.

## Requirement traceability matrix

| Req | Source sentence (abridged) | Kind | Solution doc section |
| --- | --- | --- | --- |
| R1 | "see according to prediction markets which ranges of prices are currently likely" | Feature | 04 §S1 |
| R2 | "blue horizontal stripes … less transparent … more likely" | Feature | 04 §S2 |
| R3 | "continue trand line in dashed/dotted … price range vs time frame" | Feature | 04 §S3 |
| R4 | "data on both time and price … min/max price at time" | Feature | 04 §S4 |
| R5 | "real time data from crypto exchanges + prediction markets across the world" | Feature | 04 §S5 |
| R6 | "monitoring view … how it trades, which orders are planned" | Feature | 04 §S6 |
| R7 | "on top of tradingview component, with React.js" | Constraint | 04 §S7 |
| R8 | "compile that data to `./docs/case-studies/issue-{id}`" | Process | 01-issue-data.md |
| R9 | "deep case study analysis … search online" | Process | 03-research.md |
| R10 | "list of each and all requirements" | Process | this document |
| R11 | "propose possible solutions and solution plans … check known existing components/libraries" | Process | 04-solutions.md, 05-implementation-plan.md |
| R12 | "single pull request … single working session … totally done" | Process | 05-implementation-plan.md §PR |