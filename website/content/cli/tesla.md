---
title: Tesla
subtitle: Universal multi-stack test runner, static hygiene scanner, Rule 3 EXE guard & log compactor.
category: CLIs
icon: shield-check
---

Crate: `utils/tesla/` (Rust 2024). Auto-detects Rust, ANT JS/TS, Node/pnpm, Python, `Agent-Instructions`, and optional `.tesla.toml` configs.

## Subcommands

- ⚡ `tesla run [dir]` — runs scoped/full checks (`--changed`, `--mode quick|standard|full`, `--strict`, `--only`, `--skip`, `--filter`, `--timeout`, `--fail-fast`, `--no-hygiene`, `--json`, `--pretty`, `--verbose`, `--max-lines`).
- ⚡ `tesla hygiene [dir] [--strict] [--json]` — checks tracked secrets, hardcoded `C:\Users\<real_user>\` paths, `rules/AGENTS.md` byte cap (`19,000` B warn / `24,000` B error), broken Markdown links, and `library.json` integrity.
- ⚡ `tesla detect [dir] [--json]` — lists discovered targets without running checks.
- ⚡ `tesla init [dir] [--force]` — writes a starter `.tesla.toml`.
- ⚡ `tesla roll [file|-] [--budget 80] [--context 2] [--keep-external] [--json]` — strips ANSI/`\r`, folds external stack frames, deduplicates repeated lines into `[×N]`, and extracts error blocks.
- ⚡ `tesla log-stats [file|-] [--json]` — emits line/error/warning counts and top 10 normalized signatures.

## Fast by Default

- `--changed` tests the changed crates and the crates that depend on them; a docs-only edit at the root runs hygiene alone.
- ANT, Python and custom checks run beside a single cargo command, and results still print in order.
- Tests compile under their own, longer limit, so a cold build is not mistaken for a hung test.

## Safety & Token Contract

- Passing checks omit `output_tail`; failing checks auto-compact stack traces.
- Mechanically blocks Rule 3 EXE builders (`ant compile`, `cargo build --release`, `pyinstaller`, `nuitka`, `electron-builder`, `tauri build`, `iscc`, `makensis`).
- Terminates hung process trees cleanly via Windows Job Objects.
- **Exit codes**: `0` pass, `1` check/hygiene failure, `2` CLI/config error.
