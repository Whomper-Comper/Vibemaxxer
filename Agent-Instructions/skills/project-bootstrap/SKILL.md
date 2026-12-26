---
name: project-bootstrap
description: >-
  Scaffold a clean new project repo with AGENTS.md, README.md, .gitignore,
  smoke tests & runtime setup (ANT JS/TS or Python). Use when starting a repo.
---

# Project Bootstrap Playbook

## 1. Stack Defaults
- **JS/TS**: Use **ANT** (`ant init`, `ant.lock`, native `.ts` entrypoints). Activate `ant-js` for specifics.
- **Python**: Local `.venv` + `pyproject.toml` (UTF-8 aware on Windows).
- **Browser testing**: Default to **Firefox** (`C:\Program Files\Mozilla Firefox\firefox.exe`).

## 2. Baseline Files
1. `README.md` — concise purpose, prerequisites, verified run/test commands, layout.
2. `AGENTS.md` — project rules, verified commands, runtime constraints, known pitfalls.
3. `CLAUDE.md` — one line, `@AGENTS.md`, because Claude Code does not load `AGENTS.md` itself.
4. `.gitignore` — ignore `node_modules/`, `.venv/`, `__pycache__/`, `.env`, `*.log`, `dist/`, `build/`, OS temps; track lockfiles (`ant.lock`, `package.json`, `pyproject.toml`).

## 3. Init & Verify
- Run `git init` locally (do **not** push to GitHub unless requested).
- Add a minimal smoke test runnable via `tesla run .` (ANT `tests/*_test.mjs` or `scripts.test`, Rust `cargo test`, Python `tests/test_*.py`), run it, and commit the clean baseline locally if appropriate.
