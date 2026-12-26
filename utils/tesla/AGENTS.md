# Tesla — Agent Instructions

`utils/tesla/` is the universal multi-stack test runner, static hygiene scanner, and log compactor CLI (`run`, `detect`, `hygiene`, `init`, `roll`, `log-stats`).

- **Rule 3 guard**: Never add release `.exe`/installer build commands to planned checks or `.tesla.toml` custom checks (enforced in `src/safety.rs`).
- **Backward compatibility**: Honor both `.tesla.toml` / `.vibetest.toml` and `tesla:ignore` / `vibetest:ignore`.
- **Token contract**: Default `--json` emits compact JSON; passing checks omit `output_tail`; failing checks run through `logs::compact_failure_tail` unless `--verbose`.
- **Scheduling**: selection lives in `src/discover.rs` (one file per language in `src/discover/`), lanes in `src/runner.rs`. Never drop a check to save time, and keep results in planned order (`tests/schedule_tests.rs`).
- **Verify**: `cargo clippy --all-targets -- -D warnings` + `cargo test`.
