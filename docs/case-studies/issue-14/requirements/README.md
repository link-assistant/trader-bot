# Issue #14 — Requirements register

This directory is the **single source of truth** for what issue #14 actually asks
for, what was delivered, and what is still open. It replaces the prose-style
`R1–R12` list in `../02-requirements.md` as the tracking layer: the old list
remains useful as a narrative summary, but it is not granular enough to verify
requirement-by-requirement.

Baseline: PR #15 head `6912b41` (merged as `e0c3790`), audited on **2026-12-13**.
Gap closures landed in PR #16 on this branch. Statuses describe the code, not
the PR description.

## Status at a glance

| Status | Count | Meaning |
| --- | ---: | --- |
| ✅ delivered | 32 | Every acceptance criterion is met and has evidence. |
| ◐ partial | 0 | Some acceptance criteria are met; at least one is not. |
| ❌ missing | 0 | No acceptance criterion is met. |
| ❓ unverifiable | 1 | Cannot be established from repository artifacts. |
| **Total** | **33** | |

The headline result: **issue #14 is fully delivered except for one
unverifiable process constraint.** The 2026-12-13 audit found 9 partials and 1
missing requirement; all were closed in PR #16:
[REQ-005](req/REQ-005-multi-venue.md), [REQ-013](req/REQ-013-time-price-data.md),
[REQ-014](req/REQ-014-min-max-at-time.md), [REQ-017](req/REQ-017-realtime-exchange-data.md),
[REQ-018](req/REQ-018-worldwide-prediction-markets.md), [REQ-019](req/REQ-019-bot-monitoring-view.md),
[REQ-023](req/REQ-023-wallet-positions-decisions.md), [REQ-024](req/REQ-024-more-monitoring-systems.md),
[REQ-028](req/REQ-028-list-all-requirements.md), and the completion requirement
[REQ-033](req/REQ-033-everything-done.md). The only ❓ is
[REQ-032](req/REQ-032-single-session.md) ("single working session"), which no
repository artifact can prove either way.

## Why a new register

The original requirements list mixed four different things under one ID:

- an umbrella outcome (`R1` = "web view" + "price" + "ranges" + implicitly "venues");
- rendering details (`R2`, `R3`);
- an unbounded catch-all (`R6` "and so on");
- process instructions (`R8–R12`).

That made it possible to truthfully say "R4 is delivered" while the actual
acceptance criterion ("min/max price **at time**") was not met, and to omit the
issue-title requirement ("also add more monitoring systems") entirely. This
register fixes that by:

1. **Splitting** every conjunction into atomic requirements (`REQ-001`…`REQ-033`).
2. **De-duplicating** overlapping clauses: the price, ranges, venues, chart,
   bot view and monitoring systems now have distinct IDs, and cross-references
   replace repetition.
3. **Attaching evidence** to every acceptance criterion: pinned code lines,
   tests, or the document that proves it.
4. **Tracking history** per requirement, with a supporting decision record.
5. **Tracking dependencies** (`depends_on` / `blocks`, see
   [dependencies.md](dependencies.md)).
6. **Registering unresolved problems and contradictions** in
   [open-issues.md](open-issues.md).

## Files

| Path | Purpose |
| --- | --- |
| [`req/`](req/) | One file per atomic requirement. This is the authoritative record. |
| [`status.md`](status.md) | Dashboard: counts, blockers, and what would close each partial. |
| [`dependencies.md`](dependencies.md) | Dependency edges, graph, and topological order. |
| [`decisions.md`](decisions.md) | Decision log (`DEC-*`) referenced by requirement history. |
| [`open-issues.md`](open-issues.md) | Unresolved problems, ambiguities, contradictions, verification gaps (`OI-*`). |
| [`traceability.md`](traceability.md) | Generated matrix: requirement → status → dependencies → code → tests. |

## Requirement file contract

Every `req/REQ-*.md` starts with YAML front matter so it can be parsed by
tooling:

```yaml
---
id: REQ-014
title: Draw min/max price at time as a line or band overlay
status: delivered       # delivered | partial | missing | unverifiable
kind: feature            # feature | constraint | process
priority: must           # must | should | may
baseline_commit: 6912b41
last_reviewed: 2026-12-13
depends_on: ['REQ-013']
blocks: ['REQ-033']
decisions: ['DEC-007', 'DEC-012']
open_issues: ['OI-002', 'OI-010']
---
```

The body then contains, in order:

1. **Source** — the verbatim issue quote (or the explanatory clause).
2. **Acceptance criteria** — numbered `AC-1`, `AC-2`, … each with a status and
   evidence. Criteria must be observable and binary.
3. **Evidence** — code, tests, and documents, with links pinned to a commit.
4. **Dependencies** — `depends_on` and `blocks`.
5. **History** — dated changes, each tied to a decision.
6. **Notes** — scope caveats.
7. **Open issues** — links into `open-issues.md`.

Status semantics are deliberately strict:

| Status | Rule |
| --- | --- |
| `delivered` | **All** acceptance criteria met, and each has code/test/document evidence. |
| `partial` | At least one criterion is met and at least one is not. Partial is a first-class outcome, not a failure to be hidden. |
| `missing` | No criterion is met. |
| `unverifiable` | The criterion cannot be checked from the repository (for example "single working session"). Never mark it delivered by assumption. |

## How to update a requirement

1. **Never renumber** an existing ID. If a requirement is replaced, keep the
   file and mark it `superseded` in a new decision, or point it at the replacing
   ID.
2. Edit the acceptance criteria and/or status.
3. Add a row to **History** with the date, the change, and the `DEC-*` that
   justified it. If no decision exists, write one in
   [decisions.md](decisions.md) first.
4. Update `last_reviewed`.
5. If a criterion is now met, add a **pinned code/test link** as evidence.
6. If a new problem or contradiction appears, add an `OI-*` entry and link it.
7. Update [status.md](status.md), [dependencies.md](dependencies.md), and
   regenerate [traceability.md](traceability.md) (or update it by hand).
8. If scope changes, record it explicitly — do not silently rewrite the
   requirement to match the implementation.

## Verification performed

At `6912b41` (audit) and at the PR #16 head of this branch:

- `cargo test --all-features` — green on both (unit 213, 17 integration, 1
  metadata, 3 doc tests); `cargo clippy --all-features --all-targets` — zero
  warnings.
- Code inspection of `src/prediction/`, `src/monitoring/`, `web/`, `src/main.rs`,
  and `src/cli.rs`.
- Inspection of the committed demo payload `web/data/overview.json`; the
  `--monitor-export` output is byte-identical to it (CI-checked).
- Live smoke tests against the real APIs (2026-12-13): Polymarket venue served
  1000 capped, deduped history points; `aggregated` venue skipped Manifold
  gracefully on an unknown slug; config-driven monitor selected the configured
  account and traded its allocation; config-less monitor still works
  (release-workflow compatible).
- CI status of `6912b41`: Lint/Format, Tests (ubuntu/macos/windows), Browser
  Smoke, Build, MSRV 1.85, Changelog — all green.

Green CI proves the delivered slice works; it does **not** prove every
requirement is met. That is exactly the gap this register closes.

## Recommended best practices for requirement tracking

These are the practices used here, plus the ones worth adopting next.

**Structure and identity**

1. **One requirement, one file (or one record).** Stable ID, atomic scope, no
   duplicated text. Cross-reference instead of copying.
2. **Stable IDs are permanent.** Never reuse or renumber. Use `supersedes` /
   `superseded-by` fields for evolution.
3. **Atomic and testable (`INVEST`-like).** Split conjunctions ("and", "also",
   "etc.", "and so on"). Each criterion must be pass/fail, not a vibe.
4. **Separate *what* from *how*.** Requirement files say what must be true;
   `decisions.md` says how and why. This prevents implementation drift from
   silently rewriting the requirement.
5. **Keep a machine-readable header.** YAML front matter enables linting,
   dashboards, and generated traceability.

**Evidence and truth**

6. **Evidence or it did not happen.** Every delivered criterion links to a
   pinned commit + line, a named test, or a reproducible command. Avoid
   branch-relative links that rot.
7. **Status is computed from criteria, not from PR prose.** An umbrella
   "done" claim must fail if one child criterion is partial. This audit found
   the PR body and `05-implementation-plan.md` overstating completion.
8. **Make `partial` normal.** Binary done/not-done hides real progress and
   encourages rounding up.
9. **Record the verification method.** Automated test, manual browser check,
   or external API probe — say which, and when it was last run.
10. **Snapshot at a baseline.** Store the reviewed commit SHA; re-run the audit
    after significant commits.

**Change control**

11. **Every requirement change needs a decision record.** Date, context,
    options considered, decision, consequences, and approver.
12. **History is append-only.** Never edit yesterday's history row; add a new
    one that explains the change.
13. **Explicit descoping.** If the team will not deliver something, move it to
    a `deferred`/`out-of-scope` decision with the issue author's agreement.
    Do not blur it into "planned".

**Dependencies and risk**

14. **Track dependencies as a DAG.** Record `depends_on` and `blocks`; keep it
    acyclic; report the critical path to the completion requirement.
15. **Track unresolved problems separately from requirements.** Contradictions,
    ambiguities, data-quality issues and verification gaps get their own IDs
    and owners.
16. **Resolve contradictions by decision, not by prose.** Example here: "one
    or more venues, not a single source" (`OI-007`).
17. **Flag missing/incomplete requirements, not just missing code.** The
    title-level "more monitoring systems" clause was absent from the original
    list (`OI-004`).

**Automation and review**

18. **Lint the register in CI.** Validate unique IDs, allowed statuses,
    acyclic dependencies, resolvable `DEC-*`/`OI-*` links, and that every
    `delivered` requirement has at least one code/test link.
19. **Generate the matrix.** Derive `traceability.md` and status counts from
    the per-requirement records; do not maintain them by hand.
20. **Name tests after criteria** (for example `req_014_ac3_...`) so a failing
    test points directly at a requirement.
21. **Review requirements at each release**, and whenever a PR closes an issue.
22. **Link both directions.** From requirement → code/test, and from code/test
    → requirement (doc comment or test name). This makes impact analysis
    possible when a requirement changes.
23. **Prefer small, reviewable requirement diffs.** A PR that changes a
    requirement should show the old status, the new status, the evidence, and
    the decision — like a code diff.
24. **Keep process requirements honest.** "Single session", "single PR",
    "draft" are process constraints; mark them unverifiable or delivered based
    on observable evidence, not on intent.
