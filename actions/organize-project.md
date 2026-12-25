# Action: Organize & Declutter a Project

> **Summary:** Reorganize one messy project with a clear layout, keeping Git history and imports working
> **Purpose:** Audit a single messy repository or project directory, propose a clean minimal-churn folder layout, preserve Git history via `git mv`, tighten `.gitignore`, refresh `README.md` / `AGENTS.md`, and triage uncertain legacy files safely with `Delete-Request`.
> **Default Mode:** Plan-first (`/plan`) — inspects structure, imports, and Git state read-only and requires explicit approval before moving or deleting files.

---

## Quick Prompts (Copy & Paste)

### 1. Full Project Reorganization (Recommended — Plan First)
```text
/plan Follow %USERPROFILE%\.vibemaxxer\actions\organize-project.md on this project. Audit the current folder layout, root clutter, docs, scripts, tests, .gitignore, and leftover files; propose a clean, minimal-churn Before -> After reorganization plan with a Delete-Request list for anything uncertain, and wait for my approval before moving or deleting anything.
```

### 2. Docs, Onboarding & `.gitignore` Hygiene Only (No Code Moves)
```text
/plan Follow %USERPROFILE%\.vibemaxxer\actions\organize-project.md (docs & hygiene pass only): leave source folders where they are, audit and update README.md, AGENTS.md, docs/, and .gitignore to match the verified codebase, and list any stale docs or temp files in a Delete-Request.
```

### 3. Safe Clutter & Dead-File Triage
```text
/plan Follow %USERPROFILE%\.vibemaxxer\actions\organize-project.md (clutter triage only): scan this project for stray logs, duplicate scripts, backup files, scratch directories, and stale artifacts; classify every candidate into Tier A (obvious temp), Tier B (Delete-Request), and Tier C (never touch) without deleting anything yet.
```

---

## Agent Playbook (Instructions for the AI Agent)

### 1. Hard Safety Guardrails

- **Context & Git Hygiene First (Rule 1 & Rule 2)**: Read `AGENTS.md`, `README.md`, `HANDOFF.md`, and run `git status --short` before planning. Never discard, overwrite, or mix with unrelated uncommitted user changes. Never push to GitHub.
- **No Unrequested EXE Builds (Rule 3)**: Verify with tests, type checks, linters, or dev runs — never compile `.exe` binaries or installers unless explicitly requested.
- **Minimal Churn Principle**: Organize for clarity, not bureaucracy. Do not split a 3-file script into 10 nested directories, and do not rename public APIs, CLI flags, exported packages, or external entrypoints without explicitly flagging the breaking change in the `/plan`.
- **Preserve Git History**: Move tracked files with `git mv` (never delete + recreate) so `git log --follow` remains intact.
- **Strict 3-Tier `Delete-Request` Triage (Rule 8)**:
  - **Tier A (Unambiguous temp only)**: Throwaway logs/scratch files you can prove are disposable (and even then, list them in the `/plan` before deleting).
  - **Tier B (Uncertain → `Delete-Request`)**: Legacy scripts (`*_old.*`, `*.bak`), outdated docs/plans, duplicate copies, unused assets, untracked user files, or build/dist artifacts the user may still reference. **Never auto-delete** — list exact path, size, last-modified date, why it looks obsolete, and deletion risk.
  - **Tier C (Never touch)**: Active source code, tests, lockfiles (`ant.lock`, `package.json`, `Cargo.lock`, `pyproject.toml`), `.env` / secrets, databases, datasets, `.git/`, and protected files (`access-policy.toml`).
- **Runtime & Portability (Rule 7 & Rule 10)**: Default to **ANT** (`ant`) for JS/TS projects, avoid hardcoding personal usernames or absolute paths (use `$PSScriptRoot`, `%~dp0`, `import.meta.dirname`, or `%USERPROFILE%`), and never log `.env` values.

---

### 2. Phase 1 — Read-Only Structural Audit

1. **Map Workspace Inventory**:
   - Fast path: run `radiant map .` and `radiant trail . --json` for a `.gitignore`-aware tree, public symbol outline, Git status, and Tier A/B untracked triage (or fall back to `Get-ChildItem -Depth 3` + `git ls-files`).
2. **Identify Organizational Pain Points**:
   - Root directory clutter (loose helper scripts, one-off test probes, notes, exported reports, stray `.log`/`.tmp`/`.bak` files).
   - Mixed concerns (tests, docs, scripts, and source dumped together at root).
   - Hardcoded absolute paths in scripts or configs.
   - Missing, outdated, or bloated `README.md`, `AGENTS.md`, or `.gitignore`.
   - Broken relative Markdown links or stale commands documented in `README.md`.
   - Duplicate config files or superseded legacy modules.
3. **Capture Baseline Verification**:
   - Run existing non-EXE checks (`tesla run . --json`, or `ant` tests / `cargo check` / `pytest` / linter) so you can prove zero regressions after reorganizing.

---

### 3. Phase 2 — Target Architecture & Move Map (`/plan`)

Draft an implementation plan artifact (`RequestFeedback: true`) containing:

1. **Idiomatic Target Layout** (matched to the project's actual stack & size):
   - **ANT JS/TS**: `src/`, `test/`, `scripts/`, `docs/`, root `package.json`, `ant.lock`, `README.md`, `AGENTS.md`, `.gitignore`.
   - **Rust**: Standard Cargo layout (`Cargo.toml`, `src/`, `src/bin/`, `tests/`, `docs/`), or clean workspace crates when multi-crate.
   - **Python**: `src/<pkg>/` or `<pkg>/`, `tests/`, `scripts/`, `docs/`, `pyproject.toml`, local `.venv/` (gitignored), `README.md`, `AGENTS.md`.
   - **Multi-Component Monorepo**: Clean top-level component directories, each with its own focused `README.md` & `AGENTS.md`, plus concise root `README.md` & `AGENTS.md`.
2. **Exact Before → After Move Table**:
   - Every file/folder move (`Tracked -> git mv` vs. `Untracked -> Move-Item`), plus a concise reason.
3. **Reference Update List**:
   - Every import, `package.json` script, `Cargo.toml` path, `pyproject.toml` entrypoint, `.ps1`/`.cmd` launcher, CI config, Markdown link, and `library.json` launch profile (if inside `%USERPROFILE%\Downloads\Projects`) that must be updated for the new paths.
4. **Explicit `Delete-Request` Section (Tier B)**:
   - List every uncertain file/folder with path, size, last-modified timestamp, why it looks obsolete, and why deleting it could be risky.

Wait for explicit user approval before executing Phase 3.

---

### 4. Phase 3 — Clean Execution

1. **Create Target Directories & Execute Moves**:
   - Use `git mv <old> <new>` for all tracked files/folders.
   - Move approved untracked files safely via `Move-Item` (checking target non-existence first).
2. **Update All References**:
   - Update code imports, config paths, test paths, scripts (converting hardcoded absolute paths to relative `$PSScriptRoot` / `%~dp0` / `import.meta.dirname`), and Markdown links.
3. **Tighten `.gitignore` & Docs**:
   - Ensure `.gitignore` covers build/cache/temp/secret files (`node_modules/`, `target/`, `.venv/`, `__pycache__/`, `.next/`, `.env`, `*.log`, `*.tmp`) while keeping lockfiles tracked.
   - Update or create concise, verified `README.md` and project `AGENTS.md` matching the exact new structure and tested commands.
4. **Remove Only Approved Cleanup Items**:
   - Delete only Tier A temp files and explicitly approved `Delete-Request` items. Leave unapproved items untouched.
5. **Sync the Project Library (Rule 16)**:
   - If the project lives under `%USERPROFILE%\Downloads\Projects`, update its `library.json` profile if entrypoints or `cwd_subpath` changed, and run `project-sync sync` + `project-sync validate`.

---

### 5. Phase 4 — Mandatory Verification

1. **Re-Run Baseline Checks**: Run all project non-EXE tests, type checks, linters, and smoke runs; confirm they match or improve upon baseline.
2. **Stale Reference Check**: Search the repo (`Select-String`) for moved filenames/old paths to confirm zero broken imports, scripts, or Markdown links remain.
3. **Git Diff & Rename Check**: Run `git status --short` and `git diff --stat` to confirm Git tracked renames cleanly and zero unintended edits or deletions occurred.
4. **Library Sync Check (if applicable)**: Confirm `project-sync validate` exits `0`.
5. **Report Briefly**: Summarize layout changes, verification pass/fail, and any remaining unapproved `Delete-Request` items.
