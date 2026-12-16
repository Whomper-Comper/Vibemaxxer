---
name: project-organizer
description: >-
  Audit and reorganize a messy project (folder layout, git mv, docs/.gitignore
  hygiene & Delete-Request triage) without breaking imports or Git history.
---

# Project Organizer

Default to **plan-first (`/plan`)**: inspect structure (`radiant map .`), imports, and Git state read-only and present a complete Before → After move table before moving or deleting files.

## Playbook
Read `%USERPROFILE%\.gemini\config\actions\organize-project.md` (fallback: `Vibecode-QOL\actions\organize-project.md`).

## Non-Negotiable Safety Guards
1. **Preserve user work & history**: Read `AGENTS.md`, `README.md`, `HANDOFF.md`, and `git status --short` first; keep unrelated edits untouched and use `git mv` for tracked moves.
2. **Minimal churn**: Match stack idioms without over-engineering; flag any public API, CLI flag, or script break in `/plan`.
3. **3-tier `Delete-Request` triage (Rule 8)**: Never auto-delete uncertain legacy scripts, backups, old docs, or untracked user files — list them with path, size, last-modified, why obsolete, and risk.
4. **Verify & sync**: Re-run non-EXE checks (`tesla run . --json`), grep for stale path references, and run `antigravity-sync sync` + `validate` if under `%USERPROFILE%\Downloads\Antigravity`.
