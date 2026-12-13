# Trader Bot

A unified trading bot framework written in Rust with multi-exchange support, multiple trading strategies, and comprehensive testing.

[![CI/CD Pipeline](https://github.com/link-assistant/trader-bot/workflows/CI%2FCD%20Pipeline/badge.svg)](https://github.com/link-assistant/trader-bot/actions)
[![Rust Version](https://img.shields.io/badge/rust-1.85%2B-blue.svg)](https://www.rust-lang.org/)
[![License: Unlicense](https://img.shields.io/badge/license-Unlicense-blue.svg)](http://unlicense.org/)

## Quick Start

```bash
# Install
cargo install --git https://github.com/link-assistant/trader-bot.git

# Run demo mode
trader-bot --demo

# Plan mode (see orders without executing)
trader-bot --demo --plan

# With configuration file
trader-bot --config config.lino
```

## Configuration

Trader Bot uses [Links Notation](https://github.com/link-foundation/links-notation) for configuration. The indented syntax provides clear, readable configuration files.

### Simple Configuration

Create a `config.lino` file:

```
# Simple trading configuration

settings
  log_level info
  verbose false

users
  (
    broker tbank
    token TBANK_API_TOKEN
    accounts
      main
        allocation
          SBER 30
          LKOH 30
          GAZP 40
  )
```

### Multi-User Configuration

```
# Multi-user trading configuration

settings
  log_level info
  verbose false
  dry_run false

users
  (
    broker tbank
    token TBANK_API_TOKEN
    accounts
      main
        allocation
          strategy balancer
            portion 30
              allocation
                strategy hold
                ticker SBER
            portion 30
              allocation
                strategy hold
                ticker LKOH
            portion 40
              allocation
                strategy hold
                ticker GAZP
      trading
        allocation
          AAPL 50
          GOOGL 50
  )
  (
    exchange binance
    "api key" BINANCE_API_KEY
    accounts
      spot_main
        allocation
          BTC 50
          ETH 50
  )
```

### Allocation Syntax

The short syntax and full recursive syntax are equivalent:

```
# Short syntax (simple allocations)
allocation
  SBER 30
  LKOH 30
  GAZP 40

# Full recursive syntax (advanced features)
allocation
  strategy balancer
    portion 30
      allocation
        strategy hold
        ticker SBER
    portion 30
      allocation
        strategy hold
        ticker LKOH
    portion 40
      allocation
        strategy hold
        ticker GAZP
```

The full syntax enables nested balancers and mixed strategies:

```
# 60% stocks, 40% crypto
allocation
  strategy balancer
    portion 60
      allocation
        strategy balancer
          portion 50
            allocation
              strategy hold
              ticker SBER
          portion 50
            allocation
              strategy hold
              ticker LKOH
    portion 40
      allocation
        strategy balancer
          portion 70
            allocation
              strategy hold
              ticker BTC
          portion 30
            allocation
              strategy hold
              ticker ETH
```

## CLI Options

```
trader-bot
  --config <path>
    Path to configuration file
    env TRADER_BOT_CONFIG

  --lenv <path>
    Path to lenv file for environment variables
    env LENV_FILE

  --log-level <level>
    values
      trace
      debug
      info
      warn
      error
    default info
    env TRADER_BOT_LOG_LEVEL

  --verbose
    Enable verbose output
    default false
    env TRADER_BOT_VERBOSE

  --dry-run
    Run without executing actual trades
    default false
    env TRADER_BOT_DRY_RUN

  --plan
    Show planned orders without executing
    default false
    env TRADER_BOT_PLAN

  --account <id>
    Specific account to use
    env TRADER_BOT_ACCOUNT

  --user <id>
    Specific user for multi-user setups
    env TRADER_BOT_USER

  --balance-interval <seconds>
    Rebalancing interval override
    env TRADER_BOT_BALANCE_INTERVAL

  --order-delay <milliseconds>
    Delay between orders
    env TRADER_BOT_ORDER_DELAY

  --run-once
    Run once and exit
    default false
    env TRADER_BOT_RUN_ONCE

  --demo
    Run with simulated exchange
    default false

  --monitor
    Run the monitoring web view: exchange prices vs prediction markets
    default false
    env TRADER_BOT_MONITOR

  --monitor-bind <address>
    Address the monitoring web view binds to
    default 127.0.0.1
    env TRADER_BOT_MONITOR_BIND

  --monitor-port <port>
    Port the monitoring web view listens on
    default 3000
    env TRADER_BOT_MONITOR_PORT

  --monitor-interval <seconds>
    Refresh interval for the monitoring loop
    env TRADER_BOT_MONITOR_INTERVAL

  --monitor-venue <venue>
    Prediction venue: "simulated", "manifold", "polymarket", or
    "aggregated" (Manifold + Polymarket fan-out)
    default simulated
    env TRADER_BOT_MONITOR_VENUE

  --monitor-market <SLUG[=SYMBOL]>
    Prediction market to monitor (repeatable or comma-separated);
    symbol is inferred from the slug unless given explicitly.
    Required for the live venues (manifold, polymarket, aggregated)
    env TRADER_BOT_MONITOR_MARKET

  --monitor-account <account-id>
    Account the monitoring panel watches; defaults to the first
    account of the loaded configuration file, or a private simulated
    account without one
    env TRADER_BOT_MONITOR_ACCOUNT

  --monitor-cors
    Enable CORS for the monitoring API
    default false
    env TRADER_BOT_MONITOR_CORS

  --monitor-live-prices
    Use live Binance prices in the monitoring view
    default false
    env TRADER_BOT_MONITOR_LIVE_PRICES

  --monitor-cache-ttl <seconds>
    Cache TTL for collected live feed data: refreshes inside the TTL window
    reuse the cached batch instead of re-hitting the venue, and a venue
    failure serves the last good batch as a stale fallback (0 disables)
    default 10
    env TRADER_BOT_MONITOR_CACHE_TTL

  --monitor-export <path>
    Write a deterministic demo overview JSON to the given path and exit
    (regenerates web/data/overview.json for the static demo)
    env TRADER_BOT_MONITOR_EXPORT
```

## Monitoring Web View

`--monitor` starts a web view (React + Lightweight Charts, served by the bot
itself — no build step) that compares exchange prices against prediction
markets (issue #14):

```sh
# Simulated venues — fully offline, good for local development and CI
trader-bot --monitor --monitor-interval 5

# Live Manifold prediction markets (symbol inferred from the slug; the
# slugs below are real markets — see https://manifold.markets)
trader-bot --monitor --monitor-venue manifold \
  --monitor-market bitcoin-above-55k-before-the-end-of \
  --monitor-market will-ethereum-reach-3000-before-eoy

# Live Polymarket markets (Gamma slug; one market fans out per venue in
# "aggregated" mode, where probabilities from both venues merge into one
# range and venues that do not know the slug are skipped)
trader-bot --monitor --monitor-venue aggregated \
  --monitor-market will-bitcoin-dip-to-35000-by-december-31-2026

# Live Binance prices alongside simulated prediction markets
trader-bot --monitor --monitor-live-prices
```

The view shows the price line, blue likelihood stripes whose opacity tracks
the prediction-market probability, a dashed projection toward the most likely
outcome spanning the markets' resolution horizon, p10/p50/p90 prediction
overlay lines derived from the prediction distribution, venue chips to switch
between prediction venues, and panels for wallet, positions, order activity,
strategy decisions and feed health. A JSON API (`/api/v1/...`, including
Prometheus-style `/api/v1/metrics` and `/api/v1/health`) backs the frontend;
operational artifacts (Prometheus scrape config, Alertmanager rules, Grafana
dashboard JSON) live under [`docs/monitoring/`](docs/monitoring/README.md).

The view also streams live prices directly from the browser over public
WebSocket feeds (Binance, Kraken, Coinbase, Bitfinex — no API keys, no
proxy) in the "Live exchange streams" panel. Collected feed data is cached
server-side (`--monitor-cache-ttl`, stale-on-error fallback) and the last
good overview payload is cached in the browser's IndexedDB, so an API outage
or a server restart keeps showing real data instead of gaps.

A static demo of the same view is deployed to GitHub Pages; when the live API
is unreachable the frontend falls back to the committed demo payload
(`web/data/overview.json`, regenerated deterministically via `--monitor-export`).

## Environment Variables

Create a `.lenv` file for sensitive credentials:

```
# API tokens (keep secret!)
TBANK_API_TOKEN: your_token_here
BINANCE_API_KEY: your_binance_key
BINANCE_API_SECRET: your_binance_secret

# Bot settings
TRADER_BOT_LOG_LEVEL: info
TRADER_BOT_VERBOSE: false
TRADER_BOT_BALANCE_INTERVAL: 3600
```

Configuration priority (highest to lowest):

```
priority
  CLI arguments
  environment variables
  configuration files
  default values
```

## Examples

```bash
# Demo mode - see the bot in action
trader-bot --demo

# Plan mode - preview orders without execution
trader-bot --demo --plan

# Verbose demo with planning
trader-bot --demo --plan --verbose

# Use specific config file
trader-bot --config trading.lino

# Override balance interval
trader-bot --config config.lino --balance-interval 1800

# Run once and exit
trader-bot --config config.lino --run-once

# Specific user and account
trader-bot --config config.lino --user user1 --account main
```

## Features

- **Trading Strategies**
  - Balancer: Automatically rebalance portfolios to target allocations
  - Scalper: Buy-low/sell-high with FIFO lot tracking
  - Hold: Maintain target allocations per asset
  - Extensible strategy trait for custom implementations

- **Recursive Allocation System**
  - Simple ticker-based allocations
  - Nested balancer strategies
  - Mix strategies (e.g., 50% balancer, 30% scalper, 20% hold)

- **Multi-Exchange Support**
  - T-Bank (formerly Tinkoff Investments)
  - Binance (spot trading)
  - Interactive Brokers (TWS/IB Gateway)
  - Extensible for other brokers

- **Multi-User/Multi-Account**
  - Multiple broker connections per configuration
  - Multiple accounts per broker
  - Individual allocation per account

- **Market Simulator**
  - Built-in simulator for testing
  - Scenario-based backtesting

## Architecture

```
src/
├── adapters/          # Exchange-specific implementations
│   ├── binance.rs
│   ├── interactive_brokers.rs
│   └── tbank.rs
├── config/            # Configuration management
├── domain/            # Core business types
│   ├── allocation.rs  # Recursive allocation system
│   ├── user.rs        # User/Account models
│   ├── wallet.rs      # Portfolio types
│   └── ...
├── exchange/          # Exchange abstraction layer
├── simulator/         # Market simulation
└── strategy/          # Trading strategies
    ├── balancer/      # Portfolio rebalancing
    ├── scalper.rs     # Scalping strategy
    └── holding.rs     # Position holding
```

Key design principles:

```
principles
  modularity
    Independent composable modules
  separation_of_concerns
    Domain logic separate from APIs
  strategy_pattern
    Composable strategies via Strategy trait
  testability
    Pure calculation logic with comprehensive tests
  links_notation
    Human readable configuration
```

## Development

```bash
# Format code
cargo fmt

# Run lints
cargo clippy --all-targets --all-features

# Run tests
cargo test

# Build
cargo build --release
```

## Testing

```bash
# Unit tests
cargo test --lib

# Integration tests
cargo test --test integration_test

# Specific test
cargo test allocation
```

## License

[Unlicense](LICENSE) - Public Domain

## References

- [Links Notation](https://github.com/link-foundation/links-notation) - Configuration format
- [lino-arguments](https://github.com/link-foundation/lino-arguments) - Unified configuration system
- [lino-env](https://github.com/link-foundation/lino-env) - Environment file format
- [code-architecture-principles](https://github.com/link-foundation/code-architecture-principles) - Architecture guidelines
