# SigmaOS-task-scheduler

Task scheduler — cron-style recurring jobs and at-style one-shot jobs with persistent job store (cron/systemd-timer-inspired)

- **Category:** System Services
- **Engine:** task-scheduler
- **Tier:** 2
- **Language:** Rust
- **Provides:** `sigmaos-task-scheduler`

Part of the [SigmaOS](https://github.com/AaryanSinghChauhan09/SigmaOS)
multi-repository component ecosystem.

## Build & Test

```sh
cargo build
cargo test
```

## Contract

This component declares its interface in `COMPONENT.toml`:

- `provides` — capabilities other components may depend on
- `depends_on` — component names this component requires

## License

GPL-3.0-or-later — see [LICENSE](LICENSE).
