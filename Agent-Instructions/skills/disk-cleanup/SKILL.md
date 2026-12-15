---
name: disk-cleanup
description: >-
  Safely frees Windows disk space across project build artifacts (preserving
  compiled release .exes), developer caches, Antigravity (~/.gemini) chat
  media/scratch/backups/worktrees, optional local AI model caches, and
  read-only duplicate/tidiness audits. Activate whenever the user asks to clean
  up their computer, free disk space, clear Antigravity files, or scan for
  duplicate/empty/temp junk files.
---

# Disk & Antigravity Cleanup Skill

Default to **plan-first (`/plan`)**: measure read-only and get explicit approval before deleting anything.

## Action Playbooks to Load

- **Computer, Dev Caches & Antigravity (`~/.gemini`) Cleanup**:
  Read and follow `%USERPROFILE%\.gemini\config\actions\clean-computer-and-antigravity.md` (fallback: `Vibecode-QOL\actions\clean-computer-and-antigravity.md`). For fast junction-safe measurements and surgical cleanup, prefer **A SOCK** (`Vibecode-QOL\utils\a-sock`: `a-sock audit --json` / `a-sock clean --tier1 --dry-run --json`).
- **Read-Only Duplicate, Empty Folder/File & `.bak` Tidiness Audit**:
  Read and follow `%USERPROFILE%\.gemini\config\actions\duplicate-and-tidiness-audit.md` (fallback: `Vibecode-QOL\actions\duplicate-and-tidiness-audit.md`).

## Non-Negotiable Safety Guards (Fail-Safe Summary)

1. **Preserve release `.exe`s (Rule 3 & Rule 16)**: Clean Rust `target\` surgically (`target\debug\` + `target\release\{deps, build, incremental, .fingerprint, *.pdb, *.rlib}`) — never delete compiled `target\release\*.exe` binaries.
2. **Protect `~/.gemini` core state**: Never delete the active conversation folder, `.md` plans/walkthroughs, `.jsonl` transcripts, `conversations\`, `conversation_summaries.db`, `config\`, `AGENTS.md`, `mcp\`, or `bin\`.
3. **Skip Windows junctions / ReparsePoints**: Never recurse into or delete junction loops (e.g., `AppData\Local\Application Data` or localized equivalents).
4. **Verify Git & worktrees**: Confirm untracked status via `git ls-files` before deleting project spike/test leftovers; never delete an orphaned worktree with unmerged commits or local edits.
5. **Read-only duplicate scans**: Never pass auto-delete flags to duplicate scanners; always filter runtime DLLs, game engine assets, game save `.bak`s, and `.libraryignore` / 0-byte sentinel markers before presenting a grouped plan.
