---
title: finish-push Ship Flow
subtitle: Safe pre-push audit, commit, GitHub push, and post-push surgical cleanup.
category: Agent Instructions
icon: git-commit
---

`finish-push` is a PATH shim for `ant "%USERPROFILE%\.gemini\config\scripts\finish-push.mjs"`.

## Commands

- ⚡ `finish-push audit --json` — read-only Git status + `tesla` hygiene + build/log/worktree cleanup sizes
- ⚡ `finish-push push --title "feat(scope): summary" --bullet "Change" [--test] [--pr] [--clean-builds] [--dry-run] --json` — **Rule 2 gated**
- ⚡ `finish-push clean --builds|--logs|--worktrees|--all [--dry-run] --json` — always confirm sizes & paths first

## Guardrails

- Runs secret/policy blocklist and personal-email guard (`--strict-email`).
- Commits via stdin (PowerShell 5.1 safe) and never pushes with `--force`.
- Never deletes `target/release/*.exe` or dirty/unpushed worktrees.
