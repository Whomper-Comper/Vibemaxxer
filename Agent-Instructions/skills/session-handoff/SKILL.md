---
name: session-handoff
description: >-
  Write HANDOFF.md, auto-delete only unambiguously safe temp files & list
  uncertain files in Delete-Request. Use when making a handoff or switching chats.
---

# Session Handoff, Safe Cleanup & `Delete-Request`

## Step 1: Gather Ground Truth
1. Run `radiant trail .` (or `radiant map .` + `git status --short`) to gather Git state, new `TODO`/`FIXME` breadcrumbs, active project ports, and Tier A/B untracked candidates in one command.
2. Stop temporary background servers/processes you started during this session (`magnetar ports list --json` / `magnetar ports kill --port <N> --dry-run`).
3. Note what finished, what remains open/blocked, and touched files.

## Step 2: 3-Tier Cleanup Triage
- **Tier A — Safe to Auto-Delete Now**: Only 100% disposable session temps (`tmp_*`, `debug_*`, `scratch_*`, temporary `*.tmp`/`*.log`, superseded temp exports) that are untracked and not user-authored.
- **Tier B — Uncertain → `Delete-Request` (DO NOT DELETE)**: Older/legacy scripts (`*_old.*`, `*.bak`, `backup/`), old plans/docs/drafts, untracked files not created this session, build/dist artifacts the user may still be testing, unused deps, or empty legacy dirs.
- **Tier C — Never Delete**: Active source, tests, lockfiles, configs, `.env`/secrets, DBs, user media/datasets, `.git/`.

## Step 3: Write or Update `HANDOFF.md`
Use this compact structure at project root (or update the established handoff doc):

```markdown
# Session Handoff — <YYYY-MM-DD>

## Goal & Current State
- **Goal**: <1–2 sentences>
- **Status**: <Done / In Progress / Blocked>
- **Branch / Git state**: `<branch>` — <clean / N modified / N untracked>

## Completed This Session
- <Concrete change + clickable file link>

## Open Issues / Blockers
- <Exact error, failing check, or open question> (or `None`)

## Key Files & Verified Commands
- `[file](file:///...)` — <role>
- Verify: `<exact tested command>`

## Immediate Next Step
1. <Exact first action for the next chat>

## Cleanup Summary
- **Deleted (safe temp files)**: <paths, or `None`>

## Delete-Request (Needs Your Approval)
<Either `None — no uncertain files found.` or per item:>
- **`[filename](file:///exact/path)`** *(size, last modified)*
  - **What it is**: <brief description>
  - **Why it looks obsolete**: <reason>
  - **Why I didn't delete it (risk)**: <why it might still be needed>
```

## Step 4: Chat Reply Format
1. Link [HANDOFF.md](file:///...) with a 2–3 line summary (status, safe temps cleaned, next step).
2. Always include the **`Delete-Request`** section directly in chat (or `Delete-Request: none`). Wait for explicit approval before deleting any Tier B item.
