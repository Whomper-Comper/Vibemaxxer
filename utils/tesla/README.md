# Tesla

Universal pure-Rust multi-stack test runner, static hygiene scanner, and log compactor CLI with Windows Job Object timeouts and Rule 3 EXE-build guards.

Plain text is the default and written for people and agents; add `--json` when a script parses the result.

## Commands

```powershell
# Incremental test & lint verification across changed targets
tesla run . --changed

# Full verification (clippy, tests, fmt --check, --no-default-features, hygiene)
tesla run . --mode full --strict

# Run one stack (`ant` also covers Agent-Instructions suites and ANT custom checks)
tesla run . --only ant

# Static hygiene only (secrets, personal paths, AGENTS.md cap, broken links, library.json)
tesla hygiene .

# Discover targets without running anything
tesla detect .

# Roll noisy compiler/test/runtime logs into a compact, deduped error block
tesla roll build.log --budget 60
Get-Content app.log | tesla roll --budget 50
tesla log-stats build.log

# Create optional starter .tesla.toml (also honors legacy .vibetest.toml)
tesla init .
```

## Exit Codes & Empty Runs

- Exit codes: `0` passed, `1` failed, `2` wrong usage.
- An unknown stack, or an `--only` or `--filter` that matches nothing, exits `2`; the message names the stacks that were found.
- `NO CHECKS` (exit `0`) means nothing ran, for example `--changed` on a clean tree. Do not report it as a pass.

## How `run` Schedules Checks

- `--changed` selects the changed crates of a Cargo workspace and the crates that depend on them. Root docs select nothing (hygiene still runs); other root files and shared workspace files select everything.
- One cargo command runs at a time. ANT, Python and custom checks run beside it, up to 4 at once, and hygiene runs alongside. Results always print in the planned order.
- Tests compile first under `build_timeout_secs` (default 900), then run under `timeout_secs`, so a cold build no longer counts as a hung test.
- When memory is low, cargo gets fewer jobs (about one per 512 MB free, at least 4). Set `CARGO_BUILD_JOBS` to choose yourself.
- `[[custom]]` checks in `.tesla.toml` can list `paths`; with `--changed` they run only if one of those changed.

## Output & Safety Features

- Passing checks omit `output_tail` by default (`--verbose` overrides); failing checks automatically strip ANSI, fold external stack frames (`node_modules`/`.cargo/registry`/std), and deduplicate repeated lines into `[×N]`.
- Mechanically blocks Rule 3 EXE builders (`ant compile`, `cargo build --release`, `pyinstaller`, `nuitka`, `electron-builder`, `tauri build`, `iscc`, `makensis`, etc.).
- Per-check Windows Job Object timeouts kill hung child process trees cleanly.
- Supports inline `// tesla:ignore` (and legacy `// vibetest:ignore`) for intentional scanner test fixtures.
