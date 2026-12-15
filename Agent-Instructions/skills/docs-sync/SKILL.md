---
name: docs-sync
description: >-
  Pre-push documentation and project AGENTS.md sync checklist plus fast
  finish-push.mjs GitHub push and cleanup workflow (pairs with Rules 2 & 5).
  Activate before any authorized GitHub push or when asked to update docs and
  project instructions to match recent code changes.
---

# Pre-Push Docs Sync & Fast GitHub Push Workflow

Run this workflow before every authorized GitHub push (Rules 2 & 5). Never edit global `~/.gemini/AGENTS.md` (`%USERPROFILE%\.gemini\AGENTS.md`) during routine project maintenance (unless editing `Vibecode-QOL/Agent-Instructions` itself and running `sync.mjs`).

## 1. Inspect Actual Outgoing Changes
- Run a fast read-only audit (shows status, remote/branch, hygiene pre-check, and cleanup sizes in one call):
  ```powershell
  ant "$env:USERPROFILE\.gemini\config\scripts\finish-push.mjs" audit --json
  ```
- Inspect `git diff --stat` (plus `git log --oneline origin/<branch>..HEAD` if tracking a remote) so you know every changed behavior, command, config key, dependency, or workflow.

## 2. Update Project Documentation (`README.md` / `docs/`)
- Create `README.md` if missing.
- Update only sections affected by verified changes: setup, commands, config, dependencies, behavior, limitations, and troubleshooting.
- Verify every referenced file path, command, and flag exists in the current repo.

## 3. Update Project `AGENTS.md` (and Legacy Agent Files)
- Create a project `AGENTS.md` if missing.
- Keep lasting project knowledge accurate: working commands, runtime constraints, architecture decisions, known pitfalls, and pointers to detailed docs.
- If no lasting instruction changed, update a brief factual verification/status note rather than inventing filler rules or appending repetitive chat logs.

## 4. Write Commit Title/Summary & Run `finish-push.mjs push`
Compose a clear **commit title** (naming the GitHub change, e.g., `feat(scope): short summary`) and concise **change bullets** describing what it does, then run:

```powershell
ant "$env:USERPROFILE\.gemini\config\scripts\finish-push.mjs" push `
  --title "feat(scope): concise change name" `
  --bullet "First concrete change and what it does" `
  --bullet "Second concrete change / doc update" `
  --json
```

**Useful flags:**
- `--message-file <path>`: Use for longer multi-paragraph commit messages (line 1 = title, rest = body).
- `--path <p>` (repeatable) or `--paths <a,b>`: Stage only specific files when unrelated uncommitted user work must stay unstaged.
- `--no-stage`: Commit only already-staged changes.
- `--test`: Run prebuilt `vibetest run . --changed --json` before committing/pushing.
- `--pr` (`--pr-base <branch>`, `--pr-draft`): Create (or link existing) GitHub PR via `gh` when pushing a feature branch.
- `--strict-email`: Fail push if `git config user.email` is not a `@users.noreply.github.com` address (warned by default).
- `--dry-run`: Preview staged files, hygiene results, push target, and cleanup audit without modifying anything.
- `--skip-hygiene`: Skip external `vibetest hygiene` (built-in secret/policy blocklist for `.env`, `access-policy.toml`, private keys, and `AGENTS.md` byte cap still always runs).
- `--clean-builds` / `--clean-logs` / `--clean-worktrees` / `--clean-all`: Pass **only** if the user opted in upfront, or pass `--clean-builds` during `"work is finished"`.

**What `finish-push.mjs push` handles automatically in one shot:**
- Blocks sensitive local files (`.env`, `access-policy.toml`, `bot-panel-config.json`, private keys) before staging and again before committing.
- Runs prebuilt `vibetest hygiene` if present (never builds a release EXE).
- Stages, commits via stdin (Windows PowerShell 5.1 quoting-safe), and pushes without `--force` (sets `-u` automatically on new branches).
- Runs a post-push read-only cleanup audit (`cleanup_audit`) measuring surgical build caches, untracked logs, and verified-pushed worktrees.

## 5. Ask Before Post-Push Cleanup (`finish-push.mjs clean`)
Inspect `cleanup_audit` from the `push` output:
1. If `cleanup_audit.has_candidates` is `false` (and no skipped worktrees), report the push result and finish — no cleanup question needed.
2. If `cleanup_audit.has_candidates` is `true` (and the user did not already opt in upfront), reply with the push result and **ask the user** which categories they want to clear, showing the exact sizes/paths:
   - **Old builds**: exact MB/GB (explicitly note preserved `target/release/*.exe` files if any).
   - **Old logs**: exact count & size of untracked `*.log` / temp log files.
   - **Old worktrees**: exact paths of clean, remote-pushed secondary worktrees (plus any prunable metadata).
3. Once the user approves, run ONLY the approved flags:
   ```powershell
   ant "$env:USERPROFILE\.gemini\config\scripts\finish-push.mjs" clean --builds --logs --worktrees --json
   ```
   (Use `--all` only if the user approved all three categories.)
4. **Safety boundaries**:
   - Never force-remove dirty or unpushed worktrees. Any item under `cleanup_audit.worktrees.skipped` stays untouched — report it in a `Delete-Request` explaining its exact reason (`uncommitted changes` or `unpushed commit`).
   - Never delete tracked files or `target/release/*.exe` binaries.

## 6. `"work is finished"` Ship Sequence & End-of-Plan Closing Prompt
- **After finishing any plan or implementation task**, always add a standalone closing paragraph at the end of your reply:
  > **Ready to ship?** Want me to push these changes to GitHub, build the final release `.exe` *(if applicable)*, or both? *(Reply **"work is finished"** to build the final `.exe`, push to GitHub, auto-clean surgical build caches, and ask before clearing logs/worktrees.)*
- **When the user replies `"work is finished"`**:
  1. If the project has an executable target, run the **`windows-exe-release`** skill to build and smoke-test the final release `.exe`.
  2. Complete Steps 1–3 above (`docs-sync`), write the commit title & bullets, and run `finish-push.mjs push --clean-builds --title "..." --bullet "..." --json` (auto-cleans surgical builds while verifying release `.exe`s remain intact).
  3. Report the EXE, push, and build-cleanup results, and **still ask before clearing untracked logs or pushed worktrees** (`finish-push.mjs clean --logs --worktrees --json`).
