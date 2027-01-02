---
name: docs-sync
description: >-
  Update the docs, commit and push with finish-push, check GitHub Actions. For every push
  and "work is finished".
---

# Update the Docs, Then Push

## 1. See what goes out

Run `finish-push audit` (Git state, hygiene, what could be cleaned up) and `radiant diff .` (or `git diff --stat` and `git log --oneline origin/<branch>..HEAD`). Look for every changed command, flag, dependency, setting and behaviour.

## 2. Update the docs

- **`README.md` and `docs/`**: create the README if it is missing. Change only what the work affects, and check that the paths, flags and commands named there exist.
- **The project's `AGENTS.md`**: create it if it is missing. Keep commands, constraints, decisions, pitfalls and links current. If no lasting rule changed, refresh its short status note.
- Never edit the installed global rules: edit `Vibecode-QOL/Agent-Instructions`, then run `vibemaxxer sync`.

## 3. Commit and push

```powershell
finish-push push --title "feat(scope): what changed" --bullet "First change" --bullet "Second change"
```

- Not installed? `ant "$env:USERPROFILE\.vibemaxxer\scripts\finish-push.mjs" push ...`
- Message from a file: `--message-file <path>`. Only some changes: `--path <p>` (repeatable), `--paths <a,b>`, or `--no-stage` for what is already staged.
- `--dry-run` previews. `--test` runs `tesla run --changed` first. `--strict-email` refuses a Git address that is not GitHub noreply. `--skip-hygiene` skips only Tesla's check; secrets, policy files and the size of `rules/AGENTS.md` are still checked.
- `--pr` also opens a pull request (`--pr-base`, `--pr-draft`), only if the user asked for one.
- It stops on secrets, policy files and hygiene errors, sets a missing upstream, and never forces a push or builds an EXE.
- Do not ask again about a push the user just requested: the safety guard lets it through in that turn. It still asks about force pushes, deleting branches, merging, EXE builds, and a push that also clears logs or worktrees.

## 4. After the push

- **GitHub Actions**: if the repository has `.github/workflows/`, run `finish-push ci`. Exit 0: passed. 1: failed, with the job, the step and a link. 3: still running or nothing started, so run it once more, then report that. Fixing a failure takes another push: ask first.
- **Deployment**: `magnetar wait url https://app.example.com --text "<something new>"`.
- **Cleanup**: if the output lists builds, logs or worktrees that could go, tell the user sizes and paths and wait. Then run `finish-push clean` with only the approved flags: `--builds`, `--logs`, `--worktrees`.
- Never force-remove worktrees with uncommitted or unpushed work; list them in a `Delete-Request`. Never delete tracked files or `target/release/*.exe`.

## 5. Closing question and "work is finished"

- **Only documentation changed** (`*.md`, `docs/`, changelogs; no code, config, script or binary): push without asking and leave out the closing question.
- **Other finished work**: end the reply with this as its own paragraph:
  > **Ready to ship?** Want me to push these changes to GitHub, build the final release `.exe` *(if there is one)*, or both? *(Reply **"work is finished"** to build the `.exe`, push to GitHub and clear build caches. I still ask before clearing logs or worktrees.)*
- **"work is finished"**: (1) `windows-exe-release`, if the project has an EXE; (2) update the docs and run `finish-push push --clean-builds` with title and bullets; (3) report, and ask before clearing logs or worktrees.
