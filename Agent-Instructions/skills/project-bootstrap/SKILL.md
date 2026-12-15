---
name: project-bootstrap
description: >-
  Scaffolds a clean new project repository with AGENTS.md, README.md,
  .gitignore, and runtime configuration (ANT for JS/TS or venv/pyproject for
  Python). Activate when the user asks to start, create, or scaffold a new
  project or repo.
---

# Project Bootstrap Playbook

Use this workflow when starting a new project from scratch.

## 1. Choose Stack Defaults
- **JavaScript / TypeScript**: Use **ANT** (`ant init`, `ant.lock`, native `.ts` entrypoints). Activate `ant-js` for ANT specifics.
- **Python**: Use a local `.venv` and `pyproject.toml` (UTF-8 aware on Windows).
- **Web / Browser testing**: Default to **Firefox** (`C:\Program Files\Mozilla Firefox\firefox.exe`) when configuring local browser previews or tests.

## 2. Create Baseline Project Files
1. `README.md` — concise purpose, prerequisites, verified run/test commands, project layout.
2. `AGENTS.md` — project-specific rules, verified commands, runtime/tooling constraints, known pitfalls.
3. `.gitignore` — ignore `node_modules/`, `.venv/`, `__pycache__/`, `.env`, `*.log`, `dist/`, `build/`, and OS temp files. Keep lockfiles (`ant.lock`, `package.json`, `pyproject.toml`) tracked.

## 3. Initialize Local Git & Verify
- Run `git init` locally (do **not** push to GitHub unless explicitly requested).
- Add a minimal smoke test runnable via `vibetest run .` (e.g., `tests/` or `package.json` `scripts.test` for ANT, `cargo test` for Rust, `tests/test_*.py` for Python) and execute it to verify the scaffold works out of the box.
- Commit the clean baseline locally if appropriate.
