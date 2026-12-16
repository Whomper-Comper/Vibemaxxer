---
name: universal-test
description: >-
  Multi-stack test runner, static hygiene & log compaction via Tesla (Rust,
  ANT JS/TS, Node/pnpm, Python, Agent-Instructions). Use for repo verification.
---

# Universal Testing, Hygiene & Log Compaction (`tesla`)

Use **`tesla`** (on PATH; fallback: `cargo run --quiet --manifest-path "$env:USERPROFILE\Downloads\Vibecode-QOL\utils\tesla\Cargo.toml" --`) to verify Rust, ANT JS/TS, Node/pnpm, Python, and `Agent-Instructions` repos without compiling release EXEs (Rule 3). Pair with **`pharos`** (`doctor`, `sync-status`, `tokens`) and **`radiant`** (`watch`, `diff`) as needed.

## 1. Core Commands

```powershell
tesla run . --changed --json               # Default day-to-day check (touched targets only, minimal tokens)
tesla hygiene . --json                     # Static hygiene only (secrets, PII paths, AGENTS.md cap, links, library.json)
tesla run . --filter utils/ --json         # Scoped check on one subfolder or stack (--only rust,ant)
tesla run . --mode full --strict --json    # Full pre-push / bug-hunt gate (tests + clippy + fmt + no-default-features + hygiene)
tesla detect . --json                      # Read-only stack discovery
tesla roll build.log --budget 60 --json    # Compact noisy compiler/test/runtime logs (or pipe stdin)
tesla log-stats build.log --json           # Error/warning counts & top repeated signatures
```

## 2. Token-Efficiency Rules
- Skip `tesla` on pure questions, planning turns, or tiny non-code copy edits.
- Prefer `--changed --json` or `--filter <path> --json` for routine edits; use `--mode quick` for fast syntax/hygiene loops and `--mode full --strict` before major finishes or pushes.
- Passing checks omit `output_tail`; failing checks automatically strip ANSI, fold external stack frames, and deduplicate repeats into `[×N]` (`--verbose` only when raw logs are needed).

## 3. Writing High-Signal Tests
1. Test real behavior & edge cases (error paths, Windows quoting/paths, serialization round-trips, CLI flags) — not trivial getters.
2. Isolate FS & processes (`tempfile`/`os.tmpdir()`, Windows Job Objects / cleanup) so tests never mutate host files or leak child processes.
3. Never embed real secrets or usernames — use synthetic placeholders (`YOUR_USER`, `testuser`, `192.0.2.x`) or inline `// tesla:ignore` (legacy `// vibetest:ignore` also honored).
4. Run `tesla init .` only when a repo needs custom checks or `ignore_paths` in `.tesla.toml` (Rule 3 EXE builders remain mechanically blocked).
