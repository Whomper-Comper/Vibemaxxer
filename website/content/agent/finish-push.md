---
title: finish-push
subtitle: Commit, push, wait for GitHub Actions, and clean up.
category: For Agents
icon: git-commit
---

## Commands

- ⚡ `finish-push audit` shows the Git state, hygiene findings and what could be cleaned up
- ⚡ `finish-push push --title "feat(app): summary" --bullet "Change"` commits and pushes
- ⚡ `finish-push ci` waits for GitHub Actions on the pushed commit
- ⚡ `finish-push clean --builds` removes what you approved: `--builds`, `--logs`, `--worktrees` or `--all`

Useful options of `push`: `--dry-run` for a preview, `--test` to run the tests first, `--pr` to open a pull request, `--clean-builds` to remove build files afterwards. `clean` has `--dry-run` too.

## Did the Checks Pass?

`finish-push ci` ends with `0` if everything passed, `1` if something failed, and `3` if it is still running or nothing started. After a failure it names the workflow, the job and the step, with a link. Public repositories need no login; for private ones, set `GITHUB_TOKEN`.

## What It Never Does

- Push secrets, `.env` or policy files: it stops and names them
- Force a push
- Delete release EXEs, or worktrees with unfinished work
- Build an EXE
