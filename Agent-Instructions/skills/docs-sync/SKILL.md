---
name: docs-sync
description: >-
  Pre-push documentation and project AGENTS.md sync checklist (pairs with Rule
  5). Activate before any authorized GitHub push or when asked to update docs
  and project instructions to match recent code changes.
---

# Pre-Push Docs & `AGENTS.md` Sync Checklist

Run this workflow before every authorized GitHub push (Rule 5). Never edit global `~/.gemini/AGENTS.md` (`%USERPROFILE%\.gemini\AGENTS.md`) during routine project maintenance.

## 1. Inspect Actual Outgoing Changes
- Run `git status --short` and `git diff --stat` (plus `git log --oneline origin/<branch>..HEAD` if tracking a remote).
- List every changed behavior, CLI command, config key, environment variable, dependency, or workflow.

## 2. Update Project Documentation (`README.md` / `docs/`)
- Create `README.md` if missing.
- Update only sections affected by verified changes: setup, commands, config, dependencies, behavior, limitations, and troubleshooting.
- Verify every referenced file path, command, and flag exists in the current repo.

## 3. Update Project `AGENTS.md` (and Legacy Agent Files)
- Create a project `AGENTS.md` if missing.
- Keep lasting project knowledge accurate: working commands, runtime constraints, architecture decisions, known pitfalls, and pointers to detailed docs.
- If no lasting instruction changed, update a brief factual verification/status note rather than inventing filler rules or appending repetitive chat logs.

## 4. Final Pre-Push Verification
- Confirm all doc edits are included in the local commit(s) to be pushed.
- Confirm target repository, remote, branch, and outgoing diff (`git status`, `git remote -v`, `git branch --show-current`) before running `git push`.

## 5. Post-Push Old Worktree Cleanup
After the authorized push succeeds:
1. Inspect existing worktrees with `git worktree list`.
2. For each old secondary worktree (never the main active checkout):
   - Confirm it has **no uncommitted or untracked changes** (`git -C <wt> status --short` is empty).
   - Confirm its `HEAD` commit is **already on the remote** (e.g., `git branch -r --contains <head>` is non-empty).
   - If both checks pass, remove it cleanly **without `--force`**: `git worktree remove <wt>`.
3. Run `git worktree prune` to clean stale worktree metadata.
4. **Never delete other project or user files** unless they are unambiguously safe disposable temp files. If a worktree is dirty, unpushed, or contains leftover files you aren't 100% sure are safe to delete, leave it intact and list it in a `Delete-Request` explaining why.
