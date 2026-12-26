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

# Which programs hold a file or folder open (anything inside it counts too)
magnetar locks C:\path\to\folder --json

# Safe process-tree termination (blocks System/svchost/explorer/self; supports --dry-run)
magnetar ports kill --port 3000 --dry-run --json
magnetar ports kill --pid 12345 --json
```

## Safety Guarantees

- Never deletes `target/release/*.exe` or `*.dll`; verifies surviving release binaries after cleanup.
- Never touches `.git/`, `.env`, `access-policy.toml`, active Antigravity chats, `.md` plans/walkthroughs, `.jsonl` transcripts, `conversations/`, `config/`, `AGENTS.md`, `mcp/`, or `bin/`.
- Skips symlinks and Windows NTFS junctions (`FILE_ATTRIBUTE_REPARSE_POINT`).
- Refuses to kill Windows system PIDs (`0`, `4`, `svchost.exe`, `explorer.exe`, `lsass.exe`, etc.) or its own PID.

## How `locks` Works

Each item is opened exclusively for an instant, which fails when another program has it open. Only those items, and `.exe` files, are then looked up in Windows. A folder of 125,000 items takes about 10 seconds. Links are not followed. Items you have no permission to open are counted, not guessed. Exit code: `0` = nothing holds it, `1` = something does.

## Library Crate

Exposes `magnetar::library` and `magnetar::ports` for direct in-process use by `utils/radiant/`.
