# SigmaOS-task-scheduler

Task scheduler — cron-style recurring jobs and at-style one-shot jobs with persistent job store (cron/systemd-timer-inspired)

**Status:** Beta · stability `beta` · rust · GPL-3.0-or-later

## Component Contract

- **Provides:** `sigmaos-task-scheduler`
- **Depends on:** `SigmaOS-system`
- **Test evidence:** `18 tests: cron parse/next-run, at-jobs, run_due/dry-run/disable/recompute; CLI e2e verified`
- **Next milestone:** systemd timer/calendar integration, job output capture, persistence across daemon restart

## Modules

- `cron`
- `manager`
- `model`
- `runner`
- `state`

## Overview

Cron/at task scheduler — recurring cron jobs and one-shot scheduled jobs with
a persistent JSON store.

- **Category:** System Services
- **Engine:** cron/systemd-timer-inspired scheduling
- **Tier:** 2
- **Language:** Rust
- **Provides:** `sigmaos-task-scheduler`

Part of the [SigmaOS](https://github.com/AaryanSinghChauhan09/SigmaOS)
multi-repository component ecosystem.

## Features

- **Cron parser** (`cron.rs`): full 5-field format — `*`, `*/n`, `a-b`,
  `a-b/n`, comma lists, month/day names (`jan`, `mon`); 7→0 Sunday
  normalization; compact `Display`.
- **Next-run engine**: civil-date algorithm (no chrono dep) computing the
  next matching minute up to ~4 years out.
- **At jobs**: `YYYY-MM-DD HH:MM` (UTC) or unix epoch one-shots.
- **Scheduler** (`manager.rs`): job CRUD, enable/disable, `due()`,
  `run_due()` with spawn via `sh -c`, per-job last-run/runs/result,
  cron re-advance after each run, one-shot consumption.
- **Clock/Runner traits**: `SysClock`/`FakeClock`, `SysRunner`/`RecordingRunner`
  — fully deterministic tests.
- **State**: atomic JSON (`tmp`+`rename`) under `/var/lib/sigmaos-task-scheduler`
  (`--state-dir`/`SIGMAOS_TASKSCHED_STATE`).

## CLI

```sh
sigmaos-task-scheduler add-cron "*/30 * * * *" -- cmd args
sigmaos-task-scheduler add-at "2026-12-25 14:00" -- backup-now
sigmaos-task-scheduler add-at 1735689600 -- epoch-job
sigmaos-task-scheduler list | due | status
sigmaos-task-scheduler enable ID | disable ID | remove ID
sigmaos-task-scheduler run-due [--dry-run] | recompute
sigmaos-task-scheduler validate-cron "0 9 * * mon-fri"
sigmaos-task-scheduler --json <any command>
```

## Architecture

`cron.rs` (parse + next_after + civil time) · `model.rs` (Job/Schedule) ·
`state.rs` (atomic JSON) · `runner.rs` (Clock+Runner) · `manager.rs`
(`TaskScheduler<C,R>`) · `main.rs` (clap CLI).

## Honest limits

- No daemon loop yet — `run-due` is invoked externally (cron/systemd timer
  or a future `sigmaos-task-scheduler daemon` mode).
- Jobs run as the invoking user; no per-job user switching or output capture.
- DOM/DOW matching uses standard cron OR semantics? — currently AND (both
  restricted fields must match); document before relying on `*/` mixes.

## Build & Test

```sh
cargo build && cargo test   # 18 tests
cargo clippy --all-targets -- -D warnings && cargo fmt --check
```

## License

GPL-3.0-or-later — see [LICENSE](../LICENSE).

## See Also

- [Repository](https://github.com/AaryanSinghChauhan09/SigmaOS-task-scheduler)
- [README](../README.md) · [AGENTS](../AGENTS.md) · [COMPONENT.toml](../COMPONENT.toml)
- [SigmaOS Fleet Registry](https://github.com/AaryanSinghChauhan09/SigmaOS)
- [SigmaOS Documentation](https://github.com/AaryanSinghChauhan09/SigmaOS/wiki)
