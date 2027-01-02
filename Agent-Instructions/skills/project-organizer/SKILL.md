---
name: project-organizer
description: >-
  Reorganize one messy project (folders, docs, leftovers) without breaking imports or Git
  history.
---

# Project Organizer

Plan first (`/plan`): look at the structure (`radiant map .`), imports and Git state read-only, and show a complete before → after table before moving or deleting anything. Follow `%USERPROFILE%\.vibemaxxer\actions\organize-project.md` (otherwise `Vibecode-QOL\actions\`).

1. **Keep the user's work and history**: read `AGENTS.md`, `README.md`, `HANDOFF.md` and `git status --short` first, leave unrelated edits alone, and move tracked files with `git mv`.
2. **Change little**: follow the stack's conventions without over-engineering. Name in the plan every public API, command line flag or script that would break.
3. **Uncertain files**: never delete old scripts, backups, old docs or untracked user files on your own. List them in a `Delete-Request` with path, size, last change, why they look obsolete, and the risk.
4. **Verify**: run `tesla run .`, search for the old paths, and inside the projects folder run `dyson sync` and `dyson validate`.
