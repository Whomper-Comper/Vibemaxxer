---
name: docs-sync
description: >-
  Pre-push README/AGENTS.md sync checklist + finish-push.mjs GitHub push and
  post-push cleanup workflow (Rules 2 & 5). Use before authorized pushes.
---

# Pre-Push Docs Sync & Fast GitHub Push

Run before every authorized GitHub push (Rules 2 & 5). Never edit global `%USERPROFILE%\.gemini\AGENTS.md` during routine project maintenance (only inside `Vibecode-QOL/Agent-Instructions` + `sync.mjs`).

## 1. Audit Outgoing Changes
```powershell
ant "$env:USERPROFILE\.gemini\config\scripts\finish-push.mjs" audit --json
```
Inspect `radiant diff .` (or `git diff --stat` + `git log --oneline origin/<branch>..HEAD`) to catch every changed command, flag, dependency, config, or behavior.

## 2. Sync Docs & Project `AGENTS.md`
- **`README.md` / `docs/`**: Create if missing; update only sections affected by verified changes; confirm all referenced paths, flags, and commands exist.
- **Project `AGENTS.md`**: Create if missing; keep commands, constraints, decisions, pitfalls, and doc pointers current (if no lasting rule changed, refresh a brief factual status note).

## 3. Commit & Push via `finish-push.mjs`
Compose a crisp **commit title** (`feat(scope): summary`) and concrete **`--bullet`** lines:
```powershell
ant "$env:USERPROFILE\.gemini\config\scripts\finish-push.mjs" push `
  --title "feat(scope): concise change name" `
  --bullet "First concrete change" `
  --bullet "Second change / doc update" `
  --json
```
**Key flags**: `--message-file <path>`, `--path <p>` / `--paths <a,b>`, `--no-stage`, `--test` (runs prebuilt `tesla run --changed --json`), `--pr` (`--pr-base`, `--pr-draft`), `--strict-email`, `--dry-run`, `--skip-hygiene` (built-in `.env`/`access-policy.toml`/`AGENTS.md` cap blocklist still runs), `--clean-builds|--clean-logs|--clean-worktrees|--clean-all` (opt-in upfront or `--clean-builds` on `"work is finished"`).

Automatic guards: blocks secrets/policy files, runs prebuilt `tesla hygiene` (never compiles EXEs), commits via stdin (PS 5.1 safe), pushes without `--force` (auto `-u`), and emits `cleanup_audit`.

## 4. Ask Before Post-Push Cleanup
- If `cleanup_audit.has_candidates` is `false` (and no skipped worktrees), report push result and finish.
- Otherwise report exact sizes/paths for **builds** (noting preserved `target/release/*.exe`), **untracked logs**, and **clean remote-pushed worktrees**, and wait for approval before running ONLY approved flags:
  ```powershell
  ant "$env:USERPROFILE\.gemini\config\scripts\finish-push.mjs" clean --builds --logs --worktrees --json
  ```
- Never force-remove dirty/unpushed worktrees (`cleanup_audit.worktrees.skipped`) — list them in a `Delete-Request`. Never delete tracked files or `target/release/*.exe`.

## 5. Closing Prompt & `"work is finished"` Flow
- **Docs-only exception**: Pure documentation edits (`*.md`, `docs/`, `README.md`, `AGENTS.md`, changelogs — no code/config/script/binary changes) do **not** require asking for GitHub push permission; push directly via `finish-push.mjs` and skip the closing prompt below.
- End every completed non-doc plan/implementation reply with a standalone paragraph:
  > **Ready to ship?** Want me to push these changes to GitHub, build the final release `.exe` *(if applicable)*, or both? *(Reply **"work is finished"** to build the final `.exe`, push to GitHub, auto-clean surgical build caches, and ask before clearing logs/worktrees.)*
- On **`"work is finished"`**: (1) run `windows-exe-release` to build & smoke-test release `.exe` if applicable, (2) sync docs and run `finish-push.mjs push --clean-builds --title "..." --bullet "..." --json`, (3) report results and still ask before clearing logs or worktrees.
