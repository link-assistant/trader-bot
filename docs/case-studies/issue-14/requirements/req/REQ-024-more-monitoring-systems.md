---
id: REQ-024
title: Add more monitoring systems beyond the web view
status: delivered
kind: feature
priority: must
baseline_commit: 6912b41
last_reviewed: 2026-12-13
depends_on: ['REQ-017', 'REQ-018', 'REQ-019']
blocks: ['REQ-033']
decisions: ['DEC-011', 'DEC-019', 'DEC-012']
open_issues: ['OI-004']
---

# REQ-024 — Add more monitoring systems beyond the web view

**Status:** ✅ delivered  
**Kind:** feature · **Priority:** must · **Baseline:** `6912b41` · **Last reviewed:** 2026-12-13

## Source

> … and also add more monitoring systems (issue title).

Source: [issue #14](https://github.com/link-assistant/trader-bot/issues/14) · decomposition: [DEC-012](../decisions.md#dec-012).

## Acceptance criteria

- ✅ **AC-1** — Per-feed health with staleness/connectivity is exposed.
  - Evidence: [src/monitoring/server.rs:130-142](https://github.com/link-assistant/trader-bot/blob/fdcf629/src/monitoring/server.rs#L130-L142)
- ✅ **AC-2** — Prometheus-format metrics are exposed.
  - Evidence: [src/monitoring/server.rs:143-152](https://github.com/link-assistant/trader-bot/blob/fdcf629/src/monitoring/server.rs#L143-L152) and the metrics body builder below it
- ✅ **AC-3** — A UI health panel exists.
  - Evidence: `HealthPanel` at [web/app.js:947-999](https://github.com/link-assistant/trader-bot/blob/c129fcb/web/app.js#L947-L999)
- ✅ **AC-4** — Dashboards and alerting (Grafana/Alertmanager) are delivered.
  - Evidence: [docs/monitoring/](https://github.com/link-assistant/trader-bot/blob/8a57c8a/docs/monitoring) — `prometheus.yml` (scrape config), `alerts.yml` (Alertmanager rule groups: feed down, failure spike, stale data, refresh stalled), `grafana-dashboard.json` (feed health, failure rate, prices, band probabilities, staleness), `README.md` (metrics documentation). YAML/JSON validated. Alert routing is left to the operator's Alertmanager configuration (DEC-019).

## Evidence

### Code

- [src/monitoring/server.rs:130-152 (health + metrics endpoints)](https://github.com/link-assistant/trader-bot/blob/fdcf629/src/monitoring/server.rs#L130-L152)
- [web/app.js:947-999 (`HealthPanel`)](https://github.com/link-assistant/trader-bot/blob/c129fcb/web/app.js#L947-L999)
- [docs/monitoring/prometheus.yml](https://github.com/link-assistant/trader-bot/blob/8a57c8a/docs/monitoring/prometheus.yml)
- [docs/monitoring/alerts.yml](https://github.com/link-assistant/trader-bot/blob/8a57c8a/docs/monitoring/alerts.yml)
- [docs/monitoring/grafana-dashboard.json](https://github.com/link-assistant/trader-bot/blob/8a57c8a/docs/monitoring/grafana-dashboard.json)

### Tests / verification

- [health/metrics tests](https://github.com/link-assistant/trader-bot/blob/fdcf629/src/monitoring/server.rs#L499-L538)
- `docs/monitoring/*.yml` / `*.json` parse cleanly (validated at commit time).

### Documents

- [03 §5](https://github.com/link-assistant/trader-bot/blob/6912b41/docs/case-studies/issue-14/03-research.md#L201-L230)
- [04 cross-cutting](https://github.com/link-assistant/trader-bot/blob/6912b41/docs/case-studies/issue-14/04-solutions.md#L263-L273)
- [DEC-019](../decisions.md#dec-019)

## Dependencies

- **Depends on:** REQ-017, REQ-018, REQ-019
- **Blocks:** REQ-033

## History

| Date | Change | Decision / reference |
| --- | --- | --- |
| 2026-12-12 | Extracted from the issue title; not given its own R-number in 02-requirements.md. | DEC-012 |
| 2026-12-13 | Partial delivery recorded: health + metrics endpoints and panel; dashboards/alerts remain planned. | DEC-011 |
| 2026-12-13 | Delivered: `docs/monitoring/` stack artifacts (Prometheus scrape config, Alertmanager rules, Grafana dashboard, metrics README). | DEC-019 |

## Notes

This is the requirement most visibly missing from the original R1–R12 list. The
title asks for it explicitly, yet 02-requirements.md never enumerates it; R10
('each and all requirements') is therefore also affected. JSON tracing spans
remain unimplemented; structured tracing output already exists via the tracing
subscriber (noted in OI-004's resolution).

## Open issues

- [OI-004](../open-issues.md#oi-004) — resolved

