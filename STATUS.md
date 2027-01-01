# SigmaOS-task-scheduler — Status

> **Last Inspected:** 2026-12-25 | **Component ID:** `sigmaos-task-scheduler` | **License:** `GPL-3.0-or-later`

## 1. Current Working Status

- **Description:** Task scheduler — cron-style recurring jobs and at-style one-shot jobs with persistent job store (cron/systemd-timer-inspired)
- **Working State**: Working — CLI verified end-to-end
- **Declared Maturity**: Beta
- **Test Evidence**: 18 tests green (cron parse/next-run edge cases, at-jobs, run_due/dry-run/disable/recompute/spawn-failure); CLI smoke-tested (add-cron/add-at/list/due/status/validate-cron/--json)
- **Next Milestone**: daemon loop mode, systemd timer/calendar integration, per-job output capture, DOM/DOW OR-semantics audit
- **CI Workflows**: Not yet — candidate for `cargo test` matrix
- **Git State**: Local commit; GitHub repo creation pending (rate limit)

## 2. What's implemented

5-field cron parser + next-run engine · at jobs (datetime/epoch) · job
CRUD/enable/disable · due detection + spawn execution · per-job run stats ·
atomic JSON persistence · full `--json` CLI.

## 3. Architecture

`cron`/`model`/`state`/`runner`/`manager` modules; `Clock`+`Runner` traits
isolate time and process spawning for deterministic tests.

<!-- sigmaos-whats-next:begin -->

## What's next

- **Declared maturity:** `Beta`
- **Next milestone:** systemd timer/calendar integration, job output capture, persistence across daemon restart
- **Test evidence:** 18 tests: cron parse/next-run, at-jobs, run_due/dry-run/disable/recompute; CLI e2e verified
- Declared next milestone: systemd timer/calendar integration, job output capture, persistence across daemon restart
- Harden edge cases, extend differential tests against the reference behavior, and wire the component into the ISO image / dependent suites.
- Agent entry points: `AGENTS.md` (rules), `STATUS.md` (current state + fleet connections), `COMPONENT.toml` (contract), `wiki/` (full docs).

<!-- sigmaos-whats-next:end -->
