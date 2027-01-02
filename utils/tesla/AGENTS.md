# Tesla — Agent Instructions

`utils/tesla/` is the universal multi-stack test runner, static hygiene scanner, and log compactor CLI (`run`, `detect`, `hygiene`, `init`, `roll`, `log-stats`).

- **Rule 3 guard**: Never add release `.exe`/installer build commands to planned checks or `.tesla.toml` custom checks (enforced in `src/safety.rs`).
- **Backward compatibility**: Honor both `.tesla.toml` / `.vibetest.toml` and `tesla:ignore` / `vibetest:ignore`.
- **Selection & exit codes**: `--only ant` also covers Agent-Instructions suites and custom checks that ANT runs. An unknown stack or an `--only`/`--filter` that matches nothing exits `2` and names the stacks found. Clean `--changed` prints `NO CHECKS` (exit `0`).
- **Output contract**: Plain text is the default and written for agents; `--json` is for scripts. Passing checks omit `output_tail`; failing checks run through `logs::compact_failure_tail` unless `--verbose`.
- **Scheduling**: selection lives in `src/discover.rs` (one file per language in `src/discover/`), lanes in `src/runner.rs`. Never drop a check to save time, and keep results in planned order (`tests/schedule_tests.rs`).
- **Verify**: `cargo clippy --all-targets -- -D warnings` + `cargo test`.
