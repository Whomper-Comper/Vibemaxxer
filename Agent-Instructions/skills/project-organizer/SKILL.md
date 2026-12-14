---
name: project-organizer
description: >-
  Audits and cleanly reorganizes a messy project or repository (folder layout,
  git mv renames, README/AGENTS.md/.gitignore hygiene, and 3-tier
  Delete-Request triage) without breaking imports or losing history. Activate
  whenever the user asks to organize, restructure, declutter, or clean up a
  project or repository.
---

# Project Organizer Skill

Default to **plan-first (`/plan`)**: inspect structure, imports, and Git state read-only and present a complete Before → After move table before moving or deleting files.

## Action Playbook to Load

Read and follow `%USERPROFILE%\.gemini\config\actions\organize-project.md` (fallback: `Vibecode-QOL\actions\organize-project.md`).

## Non-Negotiable Safety Guards (Fail-Safe Summary)

1. **Preserve user work & history**: Read `AGENTS.md`, `README.md`, `HANDOFF.md`, and `git status --short` first; preserve unrelated uncommitted changes and use `git mv` for all tracked moves.
2. **Minimal churn**: Match the stack's idiomatic layout without over-engineering; never break public APIs, CLI flags, or scripts without flagging it in the `/plan`.
3. **3-tier `Delete-Request` triage (Rule 8)**: Never auto-delete uncertain legacy scripts, backups, old docs, or untracked user files — list them in `Delete-Request` with path, size, last-modified, why obsolete, and deletion risk.
4. **Verify & sync**: Re-run non-EXE baseline checks after moving files, grep for stale path references, and run `antigravity-sync.exe sync` + `validate` if the project lives under `%USERPROFILE%\Downloads\Antigravity`.
