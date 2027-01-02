---
name: session-handoff
description: >-
  Write HANDOFF.md, clean up temp files and open the next chat. Use for a handoff or
  switching chats.
---

# Session Handoff

## 1. Collect the facts

- `radiant trail .` shows Git state, new `TODO`/`FIXME` notes, active ports, and untracked files sorted into A and B (below).
- `magnetar ps <project>` lists programs still running from the project. Stop the ones you started: `magnetar ps <project> --stop` if they are all yours, otherwise `magnetar ports kill --pid <PID>`. Preview both with `--dry-run`.

## 2. Sort the leftovers

- **A, delete now**: only this session's temporary files that are certainly disposable, untracked and not written by the user (`tmp_*`, `debug_*`, `scratch_*`, temporary `*.tmp` and `*.log`, replaced exports).
- **B, never delete, list in the `Delete-Request`**: old scripts (`*_old.*`, `*.bak`, `backup/`), old plans, docs and drafts, untracked files from before this session, build output the user may still be testing, unused dependencies, empty old folders.
- **C, never touch**: source, tests, lockfiles, configs, `.env` and other secrets, databases, the user's media and datasets, `.git/`.

## 3. Write `HANDOFF.md`

In the project root, or update the handoff file the project already has:

```markdown
# Session Handoff, <YYYY-MM-DD>

## Goal and State
- **Goal**: <1 or 2 sentences>
- **Status**: <done / in progress / blocked>
- **Git**: `<branch>`, <clean / N modified / N untracked>

## Done This Session
- <change, with a link to the file>

## Open Issues
- <exact error, failing check or open question, or `None`>

## Key Files and Tested Commands
- `[file](file:///...)`: <role>
- Verify: `<exact command that was run>`

## Next Step
1. <exact first action for the next chat>

## Deleted
- <paths of temporary files, or `None`>

## Delete-Request (Needs Your Approval)
<`None`, or for each item:>
- **`[name](file:///exact/path)`** *(size, last change)*
  - **What it is**: <short description>
  - **Why it looks obsolete**: <reason>
  - **Why I kept it**: <how it might still be needed>
```

## 4. Open the next chat (T3 Code only)

If you have tools whose names contain `t3_`, call `t3_thread_launch` with a short `title` and this `message`:

> Read HANDOFF.md. Tell me in a few lines where things stand and what comes next, then wait for my go.

- If the user asked to carry on right away, end the message with "then carry on with the next step" instead.
- The chat opens in the same project. In a worktree, also pass `workspaceStrategy` `{"type": "existing_worktree", "worktreePath": "<this folder>"}`; otherwise it starts in the main checkout, where the file is missing.

## 5. Reply

- Link `HANDOFF.md` (and the new chat), with 2 or 3 lines: status, what you deleted, next step.
- Always include the `Delete-Request`, or `Delete-Request: none`, and wait for explicit approval before deleting anything from B.
