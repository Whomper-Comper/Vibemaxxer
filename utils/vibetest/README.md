# Vibetest (`utils/vibetest`)

Universal, token-efficient multi-stack test runner and static code-hygiene CLI for AI agents and developers. Works zero-config across **Rust**, **ANT JS/TS**, **Node/pnpm**, **Python**, and **Antigravity (`Agent-Instructions`)** repositories — with per-check Windows Job Object timeout enforcement and strict Rule 3 EXE-build protection.

## Features

- **Multi-Stack Auto-Detection (`detect` / `run`)**:
  - **Rust (`Cargo.toml`)**: `cargo check --all-targets` (`quick`), `cargo clippy --all-targets` + `cargo test` (`standard`), plus `cargo check --no-default-features` (when default features exist) & `cargo fmt --check` (`full`).
  - **ANT JS/TS (`ant.lock` / `package.json` using `ant`)**: runs `typecheck`, `lint`, and `test` via `ant` (resolving `%USERPROFILE%\.ant\bin\ant.exe` automatically). Never substitutes Node.
  - **Agent-Instructions (`rules/AGENTS.md` + `scripts/sync.mjs`)**: runs `ant scripts/sync.mjs --dry-run` plus any `tests/*_test.mjs` / `test/*_test.mjs` hook tests.
  - **Node / pnpm (`package.json`)**: runs `typecheck`, `lint`, and `test` with `pnpm.cmd` or `npm.cmd`, skipping npm's boilerplate placeholder test.
  - **Python (`pyproject.toml` / `pytest.ini` / `requirements.txt`)**: prefers `.venv\Scripts\python.exe`, runs `python -m compileall`, `ruff check .` (when installed), and `pytest -q` or `unittest discover`.
  - **Custom checks (`.vibetest.toml`)**: optional project-specific checks (`vibetest init` writes a starter template).
- **Static Hygiene & Safety Checks (`hygiene`)**:
  - **Secret & PII leak scan**: catches tracked `.env` / `access-policy.toml` / `bot-panel-config.json` / `*.key` / `*.pem` files, private keys, AWS/GitHub tokens, and hardcoded `C:\Users\<name>\` paths (supports inline `vibetest:ignore` comments and `.vibetest.toml` `ignore_paths`).
  - **Rule 3 EXE guard**: mechanically blocks `ant compile`, `cargo build --release`, `pyinstaller`, `nuitka`, `electron-builder`, `tauri build`, `iscc`, and `makensis` in both discovered scripts and custom checks.
  - **Docs & Antigravity checks**: verifies `rules/AGENTS.md` stays under the `24,000`-byte cap, checks relative Markdown links in `README.md` / `AGENTS.md`, warns if root docs are missing, and validates `library.json` when present.
- **Token-Efficient Output & Process Safety**:
  - Windows Job Object (`JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`) enforces `--timeout` (default `180s`) and terminates the entire process tree if a check hangs.
  - `--json` outputs compact single-line JSON with **zero stdout/stderr on passing checks** and a capped 25-line / 2 KiB tail on failures so AI agents don't waste context tokens.
  - `--changed` scopes runs to targets touched in `git status --porcelain`.

## Usage

```powershell
# Run via cargo without building a release EXE (allowed for verification under Rule 3)
cargo run --quiet --manifest-path utils\vibetest\Cargo.toml -- run .

# Fast incremental check on changed targets only (compact JSON for AI agents)
cargo run --quiet --manifest-path utils\vibetest\Cargo.toml -- run . --changed --json

# Fast static hygiene check only (secrets, personal paths, AGENTS.md cap, broken links)
cargo run --quiet --manifest-path utils\vibetest\Cargo.toml -- hygiene .

# Full quality gate (adds cargo fmt --check & --no-default-features; --strict fails on warnings)
cargo run --quiet --manifest-path utils\vibetest\Cargo.toml -- run . --mode full --strict

# Scope to one folder or stack
cargo run --quiet --manifest-path utils\vibetest\Cargo.toml -- run . --filter utils/ --skip fmt
cargo run --quiet --manifest-path utils\vibetest\Cargo.toml -- detect .
```

## Verification

```powershell
cd utils\vibetest
cargo clippy --all-targets
cargo test
```
