---
name: disk-cleanup
description: >-
  Free disk space safely (builds, caches, old agent data), or find duplicate files and
  empty folders.
---

# Disk and Agent Data Cleanup

Plan first (`/plan`): measure read-only and get explicit approval before deleting anything. The playbooks are in `%USERPROFILE%\.vibemaxxer\actions\` (otherwise `Vibecode-QOL\actions\`):

- **Free disk space**: follow `clean-computer-and-agents.md`. Measure with `magnetar audit --scope all`, preview with `magnetar clean --scope all --tier1 --dry-run`.
- **Duplicates, empty folders and files, `.bak` files**: follow `duplicate-and-tidiness-audit.md`. Scan with `czkawka-lite-cli scan dup|empty-folders|empty-files|temp --dir <folder>`, which never deletes.

## Limits that always apply

1. **Release programs**: never delete `target\release\*.exe` or `*.dll`. In a Rust `target\`, remove only `debug\` and, inside `release\`, `deps`, `build`, `incremental`, `.fingerprint`, `*.pdb` and `*.rlib`.
2. **Agent data**: never delete
   - in `~/.gemini`: the active conversation folder, `.md` plans and walkthroughs, `.jsonl` transcripts, `conversations\`, `conversation_summaries.db`, `config\`, `AGENTS.md`, `mcp\`, `bin\`;
   - in `~/.claude`: `projects\` (transcripts and memory), `settings.json`, `CLAUDE.md`, `skills\`, `commands\`, `plugins\`; nor `~/.claude.json`;
   - anything in `~/.t3\userdata\` (T3 Code's chats and its Antigravity profile).
3. **Junctions** (reparse points): never enter or delete them.
4. **Git**: confirm with `git ls-files` that a file is untracked. Never force-delete worktrees with uncommitted or unpushed work.
5. **Duplicates**: never delete them automatically. First leave out runtime DLLs, game assets and saves (`.bak`), `.libraryignore` and 0-byte marker files.
