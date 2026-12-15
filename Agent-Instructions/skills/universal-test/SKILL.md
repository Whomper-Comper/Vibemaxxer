---
name: universal-test
description: >-
  Universal multi-stack test runner and static code-hygiene verification using
  vibetest (Rust, ANT JS/TS, Node/pnpm, Python, Agent-Instructions). Activate
  when writing tests, verifying code quality, running repo checks, or setting up
  automated verification in any project.
---

# Universal Testing & Code Quality (`vibetest`)

Use `vibetest` (`%USERPROFILE%\Downloads\Vibecode-QOL\utils\vibetest`) to verify code quality consistently across Rust, ANT JS/TS, Node/pnpm, Python, and `Agent-Instructions` repos — without emitting release EXEs (Rule 3) or bloating chat context.

## 1. How to Invoke (Zero-EXE Verification)

Run the prebuilt `%USERPROFILE%\Downloads\Vibecode-QOL\utils\vibetest\target\release\vibetest.exe` directly when present (fastest, ~150ms hygiene), or `cargo run --quiet` as fallback. Pair with **ET** (`et doctor --json`, `et sync-status --json`), **Meerkat** (`meerkat watch`), **Dung Beetle** (`dung-beetle roll`), and **WHTMT?** (`whtmt audit .`) as needed:

```powershell
# Preferred day-to-day verification (only changed targets, compact JSON, minimal tokens)
cargo run --quiet --manifest-path "$env:USERPROFILE\Downloads\Vibecode-QOL\utils\vibetest\Cargo.toml" -- run . --changed --json

# Fast static hygiene check only (secrets, C:\Users\<name> paths, AGENTS.md cap, broken links, library.json)
cargo run --quiet --manifest-path "$env:USERPROFILE\Downloads\Vibecode-QOL\utils\vibetest\Cargo.toml" -- hygiene . --json

# Scoped check on one subfolder or stack
cargo run --quiet --manifest-path "$env:USERPROFILE\Downloads\Vibecode-QOL\utils\vibetest\Cargo.toml" -- run . --filter utils/ --json

# Full pre-push / bug-hunt gate (tests + clippy + fmt --check + --no-default-features + hygiene)
cargo run --quiet --manifest-path "$env:USERPROFILE\Downloads\Vibecode-QOL\utils\vibetest\Cargo.toml" -- run . --mode full --strict --json

# Read-only stack discovery
cargo run --quiet --manifest-path "$env:USERPROFILE\Downloads\Vibecode-QOL\utils\vibetest\Cargo.toml" -- detect .
```

## 2. Token-Efficiency Rules

- **Skip `vibetest`** for pure questions, planning turns, or tiny non-code copy edits.
- **Prefer `--changed --json`** or `--filter <path> --json` for routine edits instead of re-testing untouched crates.
- Passing checks omit stdout/stderr by default; failing checks cap tails to 25 lines / 2 KiB (`--verbose` only when debugging).
- Use `--mode quick` for rapid compile/syntax/hygiene loops; use `--mode standard` (default) or `--mode full --strict` before finishing major changes or authorized pushes.

## 3. Writing High-Signal Tests

1. **Test real behavior & edge cases**: Cover error paths, path/quoting safety on Windows, serialization/migration round-trips, boundary sizes, and CLI subcommands — not trivial getters.
2. **Isolate filesystem & processes**: Use temporary directories (`tempfile` / `os.tmpdir()`) and clean up spawned child processes (Windows Job Objects or explicit kills) so tests never leak processes or mutate repo files.
3. **Never embed real secrets or usernames**: Use synthetic placeholders (`YOUR_USER`, `testuser`, `192.0.2.x` RFC 5737 IPs) or inline `// vibetest:ignore` for intentional scanner test fixtures.
4. **Optional repo config**: Run `vibetest init .` only if a repo needs custom checks or `ignore_paths` in `.vibetest.toml` (custom checks are mechanically guarded against Rule 3 EXE builders).
