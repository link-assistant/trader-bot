# 01 — Collected Issue Data

Data collected on **2026-12-12** from the GitHub API (`gh issue view 14`) and from
the repository state at `origin/main`.

## 1. Issue metadata

| Field | Value |
| --- | --- |
| Repository | `link-assistant/trader-bot` |
| Issue number | 14 |
| Title | We need to add web view for monitoring of prices against prediction markets and also add more monitoring systems |
| State | OPEN |
| Labels | `documentation`, `enhancement` |
| Type | Feature |
| Author | @konard |
| Created | 2026-12-09 |
| URL | https://github.com/link-assistant/trader-bot/issues/14 |

## 2. Verbatim issue body

```text
For example we have bitcoin price, and we should be able to see according to
prediction markets which ranges of prices are currently likely.

So we should be able to show price ranges in blue horizontal stripes, where
less transparent stripe region is more likely region.

Also we should be able to continue trand line in dashed/dotted graph, in a
direction of these likely stripes in accordance with also price range vs time
frame.

As most prediction market contain data on both time and price, what may allow
us to draw line or likely range (min/max price at time) on the trading view
graph.

So we developing custom view for trading view graph, which should use real time
data from crypto exchanges + prediction markets across the world.

We also may need to have a monitoring view for our trading bot solution, so we
can see how it trades, which orders are planned to be placed and so on. All
done on top of tradingview component, with React.js.

We need to collect data related about the issue to this repository, make sure
we compile that data to `./docs/case-studies/issue-{id}` folder, and use it to
do deep case study analysis (also make sure to search online for additional
facts and data), list of each and all requirements from the issue, and propose
possible solutions and solution plans for each requirement (we should also
check known existing components/libraries, that solve similar problem or can
help in solutions).

Please plan and execute everything in this single pull request and a single
working session, you have unlimited time and context, as context auto-compacts
and you can continue indefinitely, until each and every requirement fully
addressed, and everything is totally done.
```

## 3. Interpretation of key phrases

| Phrase in the issue | Practical meaning |
| --- | --- |
| "bitcoin price … which ranges of prices are currently likely" | Use prediction markets (e.g. "Will BTC be above $X on date D?") to derive a probability distribution over future price ranges. |
| "blue horizontal stripes, where less transparent stripe region is more likely" | Horizontal bands on the price axis; band opacity ∝ market-implied likelihood. Blue is the fixed hue. |
| "continue trand line in dashed/dotted graph, in a direction of these likely stripes" | Project the current trend forward as a dashed/dotted line toward the high-likelihood price regions. |
| "in accordance with also price range vs time frame" | The projection must respect the market's time horizon — ranges are tied to resolution dates. |
| "prediction market contain data on both time and price … min/max price at time" | Prediction markets publish time series of prices/probabilities; use them to draw ranges (min/max price per timestamp) on the chart. |
| "custom view for trading view graph … real time data from crypto exchanges + prediction markets across the world" | A custom chart view fed by live exchange data (WebSocket) and multiple prediction-market venues globally. |
| "monitoring view for our trading bot … how it trades, which orders are planned" | Visualize bot activity: placed orders, fills, and *planned* (not yet executed) orders — the repo already models both (`Order`, `PlannedOrder`). |
| "All done on top of tradingview component, with React.js" | Frontend stack: React + a TradingView chart component. |
| "add more monitoring systems" (title) | Beyond the web view: broader observability (metrics, health, alerts) for the bot. |

## 4. Repository context at collection time

### 4.1 Crate structure (`trader-bot` v0.2.0, Rust)

Clean-architecture layout (see `src/lib.rs`):

- `domain` — `Money`, `Position`, `Wallet`, `Order` (+`OrderDirection`,
  `OrderType`, `OrderStatus`), `Trade`, `PlannedOrder`, `PlannedOrders`,
  `DesiredAllocation`, `User`
- `exchange` — `ExchangeProvider` trait (unified exchange abstraction),
  `ExchangeInfo`, `Instrument`, `MarketData`, `OrderBook`, `Ticker`
- `strategy` — `BalancerEngine`/`RebalancePlan`/`RebalanceAction`,
  `HoldingStrategy`, `ScalpingStrategy`, `Strategy`/`StrategyDecision` traits,
  recursive composition of sub-strategies
- `adapters` — `binance.rs` (placeholder; TODO list includes "implement market
  data streaming (WebSocket)"), `tbank.rs`, `interactive_brokers.rs`
- `simulator` — `SimulatedExchange`, `PriceGenerator`, `PriceModel`,
  `Scenario`/`ScenarioBuilder` (backtesting without real APIs)
- `config` — multi-user/multi-account configuration, `AllocationMode`,
  `MarginConfig`
- `cli` — clap-based CLI with `--dry-run` and `--plan` modes (plan mode computes
  orders without executing them)
- `lino_args` — env/config loading helpers

### 4.2 Key existing types relevant to the issue

- `ExchangeProvider` (`src/exchange/provider.rs`): `get_market_data`,
  `get_market_data_batch`, `get_order_book`, `place_order`, `cancel_order`,
  `get_order`, `get_active_orders`, `get_wallet`, `is_market_open`, …
  — the natural seam for adding exchange market-data streaming and for a
  parallel prediction-market provider trait.
- `Order` (`src/domain/order.rs`): full lifecycle model — `Pending → Submitted →
  PartiallyFilled → Filled`, plus `Cancelled`/`Rejected`/`Expired`; carries
  `direction`, `order_type` (Market/Limit/Stop/StopLimit), `limit_price`,
  `stop_price`, `filled_lots`, `average_fill_price`, timestamps.
- `PlannedOrder`/`PlannedOrders` (`src/domain/plan.rs`): orders that *would* be
  placed in plan mode — `symbol`, `direction`, `lots`, `estimated_price`,
  `estimated_value`, `current_percent` → `target_percent`, `reason`, grouped by
  account with buy/sell totals. This is exactly the "which orders are planned to
  be placed" data the monitoring view needs.
- `SimulatedExchange` (`src/simulator/`): lets the web view be developed and
  tested against synthetic price scenarios with no external APIs.

### 4.3 CI/CD pipeline (`.github/workflows/release.yml`)

Jobs: **Detect Changes** (`scripts/detect-code-changes.mjs` — excludes `docs/`
and `*.md` from code-change detection), **Changelog Fragment Check** (skipped
when no code changes), **Lint and Format Check** (`cargo fmt --check`,
`RUSTFLAGS=-Dwarnings cargo clippy --all-targets --all-features`, release-script
runtime check, `scripts/check-file-size.mjs` — 1000-line max for `.rs`),
**Test** (ubuntu/macos/windows matrix + doc tests), **Build Package** (release
build, `cargo package --list`, `cargo publish --dry-run --locked`), and
**Auto-release** (only on pushes to `main`).

### 4.4 Baseline verification (2026-12-12, local)

Run on a fresh clone of `origin/main` with Rust stable 1.100.1:

| Check | Command | Result |
| --- | --- | --- |
| Formatting | `cargo fmt --all -- --check` | ✅ pass |
| Lints | `RUSTFLAGS=-Dwarnings cargo clippy --all-targets --all-features` | ✅ pass (no warnings) |
| Tests | `cargo test --all-features` (unit + integration + doc tests) | ✅ pass |
| Remote CI | latest `main` run of the CI/CD pipeline | ✅ success |

This establishes a green baseline: any CI failure on the issue-14 branch is
caused by the branch's changes, not by pre-existing breakage.

### 4.5 Branch and PR conventions observed

- Branch naming: `issue-<id>-<12 hex chars>` (e.g. `issue-12-16158253f1d5`,
  `issue-9-4869cfdc4100`). This case study uses `issue-14-<12 hex>`.
- `CONTRIBUTING.md` requires a changelog fragment in `changelog.d/` for code
  changes; `docs/`-only changes are excluded by `scripts/detect-code-changes.mjs`,
  so no fragment is required for documentation-only PRs.

## 5. Collection environment notes

- `gh` CLI authenticated with `repo`, `workflow`, `read:org`, `gist` scopes.
- `websearch` was unavailable (HTTP 403) during collection; all online research
  was done with direct `webfetch` against documentation URLs (see
  [03-research.md](03-research.md) for the source list and per-source reachability).
- `docs.kalshi.com` and `grafana.com` were intermittently unreachable during the
  session; Kalshi findings come from its successfully fetched documentation index
  (`llms.txt`) and intro page. PredictIt endpoints returned 403/transport errors.