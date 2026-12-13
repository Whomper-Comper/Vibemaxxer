# Antigravity Library Launcher (`utils/antigravity-launcher`)

Pure-Rust native Windows desktop launcher (`egui`/`eframe 0.38`) and manifest sync CLI for unified Antigravity project libraries (defaults to `%USERPROFILE%\Downloads\Antigravity`, overrideable via `--root` or `ANTIGRAVITY_ROOT`).

## Features

- **`antigravity-library` (GUI)** — Native Windows app (`windows_subsystem = "windows"`) with:
  - Rule 15 sleek, flat, square pure-black UI (`#070708` canvas, `#111114` panels, `1px` hairline borders, zero glow)
  - Grouped project sidebar (`AI & Agents`, `Discord Bots & Tools`, `Web Apps`, `Utilities & Tools`, `Games & Mods`, `Archive`, plus auto-discovered custom groups)
  - Search (`/`) and filters (`ALL`, `RUNNING`, `PINNED`, `ARCHIVE`), keyboard navigation (`↑`/`↓`, `Enter` Play/Stop, `F5` Sync)
  - Windows Job Object (`JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`) process-tree management so stopping a project or exiting the launcher never leaks orphaned child processes
  - Live stdout/stderr console viewer, Firefox browser launch integration, and ~1s hot-reload of `library.json`
- **`antigravity-sync` (CLI)** — Non-destructive scanner and validator used by developers and AI agents to keep `library.json` in sync with disk folders without erasing custom launch profiles or pin state.

## Root Resolution Order

Both binaries resolve the library root directory in this order:
1. `--root <DIR>` CLI flag
2. `ANTIGRAVITY_ROOT` environment variable
3. Nearest ancestor (up to 4 levels) of the executable or current working directory containing `library.json`
4. Fallback: `%USERPROFILE%\Downloads\Antigravity` (or `$HOME/Downloads/Antigravity`)

## Build & Commands

```powershell
# Type-check without emitting binaries
cargo check

# Run unit & process-tree tests
cargo test

# Build release GUI + CLI binaries
cargo build --release

# Scan group folders and sync library.json (non-destructive)
.\target\release\antigravity-sync.exe sync

# Preview sync without writing library.json
.\target\release\antigravity-sync.exe sync --dry-run

# Remove entries whose folders were deleted
.\target\release\antigravity-sync.exe sync --prune

# Validate library.json schema, group IDs, relative paths, and profiles
.\target\release\antigravity-sync.exe validate

# List registered projects (human table or JSON)
.\target\release\antigravity-sync.exe list
.\target\release\antigravity-sync.exe list --group web-apps --json

# Add or update a custom launch profile
.\target\release\antigravity-sync.exe set-profile `
  --id "web-apps/my-app" `
  --name "Dev Server" `
  --cmd "ant" `
  --args "dev" `
  --url "http://localhost:3000" `
  --mode console `
  --make-default

# Launch the desktop GUI
.\target\release\antigravity-library.exe
```

## Conventions

- Place an empty `.libraryignore` file inside any non-project companion subfolder so `antigravity-sync` skips it.
- Keep `relative_path` relative to `settings.root_dir` (`<group>\<project>`). Never store `.env` secrets or API keys inside `library.json`.
