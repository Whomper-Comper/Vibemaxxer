---
name: disk-cleanup
description: >-
  Safe Windows/dev cache, Rust target (keeps release .exes) and agent data cleanup,
  plus read-only duplicate/empty/temp audits. Use when freeing disk space.
---

# Disk & Agent Data Cleanup

Default to **plan-first (`/plan`)**: measure read-only and get explicit approval before deleting anything.

## Action Playbooks & Tools
- **Computer, Dev Caches & Agent Data Cleanup**:
  Read `%USERPROFILE%\.vibemaxxer\actions\clean-computer-and-agents.md` (fallback: `Vibecode-QOL\actions\clean-computer-and-agents.md`). Prefer **Magnetar** (`magnetar audit --scope all --json` / `magnetar clean --tier1 --dry-run --json`) for fast junction-safe scans and surgical cleanup.
- **Read-Only Duplicate, Empty Folder/File & `.bak` Audit**:
  Read `%USERPROFILE%\.vibemaxxer\actions\duplicate-and-tidiness-audit.md` (fallback: `Vibecode-QOL\actions\duplicate-and-tidiness-audit.md`) using `czkawka-lite-cli scan dup|empty-folders|empty-files|temp --json`.

## Non-Negotiable Safety Guards
1. **Preserve release `.exe`/`.dll` (Rules 3 & 16)**: Clean Rust `target\` surgically (`target\debug\` + `target\release\{deps,build,incremental,.fingerprint,*.pdb,*.rlib}`) — never delete `target\release\*.exe`.
2. **Protect agent state**: In `~/.gemini`, never delete the active conversation folder, `.md` plans/walkthroughs, `.jsonl` transcripts, `conversations\`, `conversation_summaries.db`, `config\`, `AGENTS.md`, `mcp\`, or `bin\`. In `~/.claude`, never delete `projects\` (transcripts and memory), `settings.json`, `CLAUDE.md`, `skills\`, `commands\`, or `plugins\`; never touch `~/.claude.json`.
3. **Skip NTFS junctions / ReparsePoints**: Never descend into or delete Windows compatibility junctions.
4. **Verify Git & worktrees**: Confirm untracked status via `git ls-files`; never force-delete dirty or unpushed worktrees.
5. **Read-only duplicate scans**: Never auto-delete duplicates; filter runtime DLLs, game assets/saves (`.bak`), and `.libraryignore` / 0-byte markers first.
