---
name: disk-cleanup
description: >-
  Safe Windows/dev cache, surgical Rust target (keeps release .exes), ~/.gemini
  cleanup & read-only duplicate/empty/temp audits. Use when freeing disk space.
---

# Disk & Antigravity Cleanup

Default to **plan-first (`/plan`)**: measure read-only and get explicit approval before deleting anything.

## Action Playbooks & Tools
- **Computer, Dev Caches & `~/.gemini` Cleanup**:
  Read `%USERPROFILE%\.gemini\config\actions\clean-computer-and-antigravity.md` (fallback: `Vibecode-QOL\actions\clean-computer-and-antigravity.md`). Prefer **Magnetar** (`magnetar audit --scope all --json` / `magnetar clean --tier1 --dry-run --json`) for fast junction-safe scans and surgical cleanup.
- **Read-Only Duplicate, Empty Folder/File & `.bak` Audit**:
  Read `%USERPROFILE%\.gemini\config\actions\duplicate-and-tidiness-audit.md` (fallback: `Vibecode-QOL\actions\duplicate-and-tidiness-audit.md`) using `czkawka-lite-cli scan dup|empty-folders|empty-files|temp --json`.

## Non-Negotiable Safety Guards
1. **Preserve release `.exe`/`.dll` (Rules 3 & 16)**: Clean Rust `target\` surgically (`target\debug\` + `target\release\{deps,build,incremental,.fingerprint,*.pdb,*.rlib}`) — never delete `target\release\*.exe`.
2. **Protect `~/.gemini` core state**: Never delete the active conversation folder, `.md` plans/walkthroughs, `.jsonl` transcripts, `conversations\`, `conversation_summaries.db`, `config\`, `AGENTS.md`, `mcp\`, or `bin\`.
3. **Skip NTFS junctions / ReparsePoints**: Never descend into or delete Windows compatibility junctions.
4. **Verify Git & worktrees**: Confirm untracked status via `git ls-files`; never force-delete dirty or unpushed worktrees.
5. **Read-only duplicate scans**: Never auto-delete duplicates; filter runtime DLLs, game assets/saves (`.bak`), and `.libraryignore` / 0-byte markers first.
