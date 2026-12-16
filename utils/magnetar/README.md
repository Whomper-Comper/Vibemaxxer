# Magnetar

Pure-Rust Windows operations CLI combining parallel, junction-safe surgical disk/cache/`~/.gemini` cleanup and native Win32 listening-port & safe process-tree management.

## Commands

```powershell
# Read-only disk audit (repo, gemini, caches, or all)
magnetar audit --scope all --json

# Execute explicitly approved cleanup categories (never deletes without flags)
magnetar clean --tier1 --dry-run --json
magnetar clean --scope gemini --gemini-media --gemini-scratch --json

# Native Win32 TCP listener inspection (~10ms, matched against library.json)
magnetar ports list --json
magnetar ports check 3000 5173 --json

# Safe process-tree termination (blocks System/svchost/explorer/self; supports --dry-run)
magnetar ports kill --port 3000 --dry-run --json
magnetar ports kill --pid 12345 --json
```

## Safety Guarantees

- Never deletes `target/release/*.exe` or `*.dll`; verifies surviving release binaries after cleanup.
- Never touches `.git/`, `.env`, `access-policy.toml`, active Antigravity chats, `.md` plans/walkthroughs, `.jsonl` transcripts, `conversations/`, `config/`, `AGENTS.md`, `mcp/`, or `bin/`.
- Skips symlinks and Windows NTFS junctions (`FILE_ATTRIBUTE_REPARSE_POINT`).
- Refuses to kill Windows system PIDs (`0`, `4`, `svchost.exe`, `explorer.exe`, `lsass.exe`, etc.) or its own PID.

## Library Crate

Exposes `magnetar::library` and `magnetar::ports` for direct in-process use by `utils/radiant/`.
