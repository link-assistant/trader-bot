# Monitoring stack artifacts (REQ-024)

Operational artifacts for monitoring the trader-bot monitoring web view
beyond the built-in `/api/v1/metrics` endpoint.

## Contents

| File | Purpose |
| --- | --- |
| [`prometheus.yml`](prometheus.yml) | Prometheus scrape configuration for the bot's metrics endpoint. |
| [`alerts.yml`](alerts.yml) | Alertmanager rule groups: feed down, refresh stalled, failure spike, stale data. |
| [`grafana-dashboard.json`](grafana-dashboard.json) | Grafana dashboard: feed health, refresh rate, prices, likelihood bands. |

## Metrics exposed

The bot serves Prometheus text exposition at `GET /api/v1/metrics`
(`src/monitoring/server.rs`):

| Metric | Type | Labels | Meaning |
| --- | --- | --- | --- |
| `trader_bot_refresh_total` | counter | — | Completed monitoring refresh cycles. |
| `trader_bot_last_refresh_timestamp_ms` | gauge | — | Unix ms of the last completed refresh. |
| `trader_bot_price_last` | gauge | `symbol` | Latest exchange price per symbol. |
| `trader_bot_band_probability` | gauge | `symbol`, `low`, `high` | Likelihood band probability per price range. |
| `trader_bot_feed_up` | gauge | `feed` | 1 when the data feed is up, 0 when down. |
| `trader_bot_feed_updates_total` | counter | `feed` | Successful updates per feed. |
| `trader_bot_feed_failures_total` | counter | `feed` | Failed attempts per feed. |
| `trader_bot_feed_last_success_timestamp_ms` | gauge | `feed` | Unix ms of the last successful feed update. |

## Running the stack

1. Start the bot with the monitoring view:
   `trader-bot --monitor --monitor-bind 0.0.0.0 --monitor-port 3000`
2. Point Prometheus at it with [`prometheus.yml`](prometheus.yml)
   (`prometheus --config.file docs/monitoring/prometheus.yml`).
3. Load [`alerts.yml`](alerts.yml) into Alertmanager's rule files and
   [`grafana-dashboard.json`](grafana-dashboard.json) into Grafana.

Alert routing (email/PagerDuty/etc.) is deliberately left to the operator's
Alertmanager configuration; the rules here only define *what* to alert on.
