# Dependencies

Dependencies are recorded on every requirement as `depends_on` and `blocks`.
An edge `A → B` means **B depends on A**: B needs A's capability to be built,
verified, or accepted. Edges are capability-level, not status-level — a
delivered requirement may depend on a partial parent when the delivered
acceptance criteria only need the parent's completed part (for example the bot
panels work against the simulated account, even though real-account wiring is
still partial).

## Semantics

- **Hard dependency** — B cannot meet its acceptance criteria without A.
- **Soft / interpretive dependency** — B can be technically implemented, but
  its acceptance depends on a decision about A (for example multi-venue
  interpretation).
- `blocks` is the inverse of `depends_on` and is generated, never edited by
  hand.
- The graph must stay acyclic. A cycle means the requirement split is wrong.

## Edge table

| Requirement | Depends on | Blocks |
| --- | --- | --- |
| REQ-001 | REQ-002, REQ-003, REQ-015, REQ-016 | REQ-033 |
| REQ-002 | — | REQ-001, REQ-004, REQ-010, REQ-033 |
| REQ-003 | REQ-018 | REQ-001, REQ-004, REQ-005, REQ-006, REQ-009, REQ-010, REQ-011, REQ-012, REQ-033 |
| REQ-004 | REQ-002, REQ-003 | REQ-033 |
| REQ-005 | REQ-003, REQ-018 | REQ-033 |
| REQ-006 | REQ-003, REQ-009 | REQ-007, REQ-008, REQ-033 |
| REQ-007 | REQ-006 | REQ-033 |
| REQ-008 | REQ-006 | REQ-033 |
| REQ-009 | REQ-003 | REQ-006, REQ-033 |
| REQ-010 | REQ-002, REQ-003 | REQ-011, REQ-033 |
| REQ-011 | REQ-003, REQ-010 | REQ-033 |
| REQ-012 | REQ-003 | REQ-033 |
| REQ-013 | REQ-018 | REQ-003, REQ-009, REQ-014, REQ-033 |
| REQ-014 | REQ-013 | REQ-033 |
| REQ-015 | — | REQ-001, REQ-019, REQ-033 |
| REQ-016 | — | REQ-001, REQ-019, REQ-033 |
| REQ-017 | — | REQ-024, REQ-033 |
| REQ-018 | — | REQ-003, REQ-005, REQ-013, REQ-024, REQ-033 |
| REQ-019 | REQ-015, REQ-016 | REQ-020, REQ-021, REQ-022, REQ-023, REQ-024, REQ-033 |
| REQ-020 | REQ-019 | REQ-021, REQ-033 |
| REQ-021 | REQ-019, REQ-020 | REQ-033 |
| REQ-022 | REQ-019 | REQ-033 |
| REQ-023 | REQ-019 | REQ-033 |
| REQ-024 | REQ-017, REQ-018, REQ-019 | REQ-033 |
| REQ-025…REQ-032 | — (process; independent) | REQ-033 |
| REQ-033 | REQ-001…REQ-030 | — |

## Graph

Completion edges into `REQ-033` are omitted for readability.

```mermaid
flowchart LR
  REQ-018 --> REQ-003
  REQ-002 --> REQ-001
  REQ-003 --> REQ-001
  REQ-015 --> REQ-001
  REQ-016 --> REQ-001

  REQ-002 --> REQ-004
  REQ-003 --> REQ-004

  REQ-003 --> REQ-005
  REQ-018 --> REQ-005

  REQ-003 --> REQ-006
  REQ-009 --> REQ-006
  REQ-006 --> REQ-007
  REQ-006 --> REQ-008

  REQ-003 --> REQ-009
  REQ-002 --> REQ-010
  REQ-003 --> REQ-010
  REQ-003 --> REQ-011
  REQ-010 --> REQ-011
  REQ-003 --> REQ-012

  REQ-018 --> REQ-013
  REQ-013 --> REQ-014

  REQ-015 --> REQ-019
  REQ-016 --> REQ-019
  REQ-019 --> REQ-020
  REQ-019 --> REQ-021
  REQ-020 --> REQ-021
  REQ-019 --> REQ-022
  REQ-019 --> REQ-023

  REQ-017 --> REQ-024
  REQ-018 --> REQ-024
  REQ-019 --> REQ-024
```

## Topological order (build order)

Kahn layering of the current graph:

| Level | Requirements |
| ---: | --- |
| 0 | REQ-002, REQ-015, REQ-016, REQ-017, REQ-018, REQ-025, REQ-026, REQ-027, REQ-028, REQ-029, REQ-030, REQ-031, REQ-032 |
| 1 | REQ-003, REQ-013, REQ-019 |
| 2 | REQ-001, REQ-004, REQ-005, REQ-009, REQ-010, REQ-012, REQ-014, REQ-020, REQ-022, REQ-023, REQ-024 |
| 3 | REQ-006, REQ-011, REQ-021 |
| 4 | REQ-007, REQ-008 |
| 5 | REQ-033 |

## Critical dependency paths

**Data → range → per-time overlay:**

```
REQ-018 (prediction venue) → REQ-013 (time+price data) → REQ-014 (min/max at time) → REQ-033
```

**Venue breadth:**

```
REQ-018 (prediction venue) → REQ-005 (multi-venue) → REQ-033
```

**Bot observability:**

```
REQ-019 (bot view) → REQ-023 (wallet/positions/decisions) → REQ-033
```

[REQ-018](req/REQ-018-worldwide-prediction-markets.md) was the highest-leverage
requirement in the 2026-12-13 audit: it blocked the data, range, multi-venue,
and monitoring requirements, and closing it (Polymarket + aggregator, DEC-015)
unlocked REQ-005, REQ-013 and REQ-014 in one step. All edges below are now
satisfied; the graph is unchanged because dependency edges are capability-level,
not status-level.

## What is intentionally *not* a dependency

- `REQ-017` (real-time exchange feeds) does **not** block `REQ-002` (show the
  current price): the simulated exchange and optional Binance REST path already
  provide a price.
- `REQ-024` (more monitoring systems) does **not** block the chart; it is a
  parallel observability track.
- `REQ-031` (single PR) and `REQ-032` (single session) are process constraints;
  they do not gate feature delivery.
