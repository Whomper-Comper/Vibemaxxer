# Magnetar

Pure-Rust Windows operations CLI for waiting until something is ready, listing or stopping project programs, inspecting TCP ports, checking file locks, and junction-safe surgical disk/`~/.gemini` cleanup.

Plain text is the default and written for people and agents; add `--json` when a script parses the result.

## Commands

```powershell
# Wait until something is ready (one-line output; exit 0 ready, 1 failed, 2 usage, 3 timed out)
magnetar wait port 3000
magnetar wait port 3000 --gone
magnetar wait url http://127.0.0.1:3000 --text "ok"
magnetar wait log app.log "ready" --fail "error"
magnetar wait file out.txt
magnetar wait exit 12345 --timeout 110

# Programs running from project folders (never stops agents, editors, terminals or Windows)
magnetar ps
magnetar ps my-app --stop --dry-run

# Native Win32 TCP listener inspection (matched against library.json)
magnetar ports list
magnetar ports list --all                  # also lists the ports of Windows itself
magnetar ports check 3000 5173
magnetar ports kill --port 3000 --dry-run
magnetar ports kill --pid 12345

# Which programs hold a file or folder open (anything inside it counts too)
magnetar locks C:\path\to\folder

# Read-only disk audit (repo, gemini, caches, or all)
magnetar audit --scope all

# Execute explicitly approved cleanup categories (never deletes without flags)
magnetar clean --tier1 --dry-run
magnetar clean --scope gemini --gemini-media --gemini-scratch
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
