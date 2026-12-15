# Vibetest — Agent Guidance

- **Crate location**: `utils/vibetest/` (pure-Rust universal multi-stack test runner & hygiene CLI).
- **Modules**:
  - `src/safety.rs`: Hard Rule 3 EXE/installer command blocker (`forbidden_exe_builder_reason`, `script_body_has_exe_builder`).
  - `src/discover.rs`: Zero-config multi-stack detector (Rust, ANT, Node/pnpm, Python, `Agent-Instructions`, `.vibetest.toml` custom checks) with `--changed` Git scoping.
  - `src/hygiene.rs`: Fast static checks (tracked secret files, secret values, hardcoded `C:\Users\<name>\` paths, `rules/AGENTS.md` byte cap, local Markdown links, `library.json` integrity).
  - `src/runner.rs` & `src/win_job.rs`: Bounded output capture, Windows Job Object timeout + process-tree termination, compact token-efficient failure tails.
  - `src/report.rs` & `src/bin/vibetest.rs`: Compact `--json` and human summary output (`run`, `detect`, `hygiene`, `init`).
- **Token hygiene**: Keep `--json` passing checks free of stdout/stderr noise; cap failure tails (`--max-lines 25`, 2 KiB default) unless `--verbose` is passed.
- **Verification**:
  - `cargo clippy --all-targets` and `cargo test` inside `utils/vibetest/`.
  - `cargo run --quiet --manifest-path utils\vibetest\Cargo.toml -- hygiene .` for fast repo-wide static checks.
  - Never add release EXE build commands (`cargo build --release`, `ant compile`, etc.) into default checks or `.vibetest.toml`.
