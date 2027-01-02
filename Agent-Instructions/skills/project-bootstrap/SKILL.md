---
name: project-bootstrap
description: >-
  Start a new project or repo: ANT or Python setup, README, AGENTS.md, .gitignore, first
  test.
---

# New Project

1. **Stack**: JS/TS runs on ANT (`ant init`, `ant.lock`, `.ts` entry files; details in `ant-js`). Python gets a local `.venv` and a `pyproject.toml`, and opens files as UTF-8 explicitly. Test web pages in Firefox.
2. **`README.md`**: purpose, requirements, tested run and test commands, layout.
3. **`AGENTS.md`**: the project's rules, tested commands, runtime limits, known pitfalls.
4. **`.gitignore`**: `node_modules/`, `.venv/`, `__pycache__/`, `.env`, `*.log`, `dist/`, `build/`, system temp files. Keep `package.json`, `ant.lock` and `pyproject.toml` tracked.
5. **A first test** that `tesla run .` finds: ANT `tests/*_test.mjs` or `scripts.test`, Rust `cargo test`, Python `tests/test_*.py`. Run it.
6. **`git init`**, locally. Push only if the user asks.
7. **`dyson setup`** adds what is still missing and overwrites nothing: `CLAUDE.md` (imports `AGENTS.md`, which Claude Code does not load by itself) and `t3.json` (the run and test commands; in T3 Code the user adds them with one click under "From t3.json" in the project's action menu). In the projects folder, also run `dyson sync` and `dyson validate`.
8. Commit the clean start locally if that fits.
