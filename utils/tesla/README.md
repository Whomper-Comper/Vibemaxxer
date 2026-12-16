# Tesla

Universal, token-efficient pure-Rust multi-stack test runner, static hygiene scanner, and log compactor CLI with Windows Job Object timeouts and Rule 3 EXE-build guards.

## Commands

```powershell
# Incremental test & lint verification across changed targets (minimal tokens)
tesla run . --changed --json

# Full verification (clippy, tests, fmt --check, --no-default-features, hygiene)
tesla run . --mode full --strict --json

# Static hygiene only (secrets, personal paths, AGENTS.md cap, broken links, library.json)
tesla hygiene . --json

# Discover targets without running anything
tesla detect . --json

# Roll noisy compiler/test/runtime logs into a compact, deduped error block
tesla roll build.log --budget 60 --json
Get-Content app.log | tesla roll --budget 50
tesla log-stats build.log --json

# Create optional starter .tesla.toml (also honors legacy .vibetest.toml)
tesla init .
```

## Token & Safety Features

- Passing checks omit `output_tail` by default (`--verbose` overrides); failing checks automatically strip ANSI, fold external stack frames (`node_modules`/`.cargo/registry`/std), and deduplicate repeated lines into `[×N]`.
- Mechanically blocks Rule 3 EXE builders (`ant compile`, `cargo build --release`, `pyinstaller`, `nuitka`, `electron-builder`, `tauri build`, `iscc`, `makensis`, etc.).
- Per-check Windows Job Object timeouts kill hung child process trees cleanly.
- Supports inline `// tesla:ignore` (and legacy `// vibetest:ignore`) for intentional scanner test fixtures.
