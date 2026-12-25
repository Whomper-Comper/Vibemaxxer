# Project Library (`utils/project-library`)

Pure-Rust native Windows desktop launcher (`egui`/`eframe 0.38`) and manifest sync CLI for the projects folder that all your coding agents share (default `%USERPROFILE%\Downloads\Projects`).

Includes an optional (enabled by default) unified **`LIBRARY | BOT PANEL`** workspace powered by [`utils/local-bot-control-panel`](../local-bot-control-panel/), while allowing both apps to be built and run independently.

## Features

- **`project-library` (GUI)** — Native Windows app (`windows_subsystem = "windows"`) with:
  - Rule 15 sleek, flat, square pure-black UI (`#070708` canvas, `#111114` panels, `1px` hairline borders, zero glow)
  - **Unified Workspace Switcher (`LIBRARY | BOT PANEL`)**: Switch seamlessly between launching local coding projects and managing local Windows / remote Oracle VM Discord bots in one window (`--view library` or `--view bots`), plus a quick **`OPEN IN BOT PANEL`** button on Discord bot entries
  - **Decoupled Build Option**: Compile pure Project Library without the bot panel via `cargo check --no-default-features`
  - Grouped project sidebar (`AI & Agents`, `Discord Bots & Tools`, `Web Apps`, `Utilities & Tools`, `Games & Mods`, `Archive`, plus auto-discovered custom groups)
  - Search (`/`) and filters (`ALL`, `RUNNING`, `PINNED`, `ARCHIVE`), keyboard navigation (`↑`/`↓`, `Enter` Play/Stop, `F5` Sync)
  - Windows Job Object (`JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`) process-tree management across both Library apps and Local Bots so closing the window never leaks orphaned processes
  - Live stdout/stderr console viewer, Firefox browser launch integration, and ~1s hot-reload of `library.json`
- **`project-sync` (CLI)** — Non-destructive scanner and validator used by developers and AI agents to keep `library.json` in sync with disk folders without erasing custom launch profiles or pin state.

## Root Resolution Order

Both binaries resolve the library root directory in this order:
1. `--root <DIR>` CLI flag
2. `VIBEMAXXER_PROJECTS_DIR`, then `ANTIGRAVITY_ROOT` (older name)
3. Nearest ancestor (up to 4 levels) of the executable or current working directory containing `library.json`
4. `%USERPROFILE%\Downloads\Projects`, then the earlier default `%USERPROFILE%\Downloads\Antigravity`

The other Vibemaxxer tools use the same environment variables and default folders (`utils/projects-dir`).

## Moving the Projects Folder

```powershell
project-sync relocate --to "%USERPROFILE%\Downloads\Projects" --dry-run
project-sync relocate --to "%USERPROFILE%\Downloads\Projects"
```

Renames the folder on the same drive, leaves a link at the old path so existing shortcuts, virtual environments and MCP settings keep working, updates `library.json`, and lists other files that still name the old path. It refuses to run while a program is running from the folder, and undoes the move if a step fails.

The older command names `antigravity-library` and `antigravity-sync` still work after installation.

## Build & Commands

```powershell
# Type-check unified build (default) and decoupled Library-only build
cargo check
cargo check --no-default-features

# Run unit & process-tree tests
cargo test

# Build release GUI + CLI binaries
cargo build --release

# Scan group folders and sync library.json (non-destructive)
..\target\release\project-sync.exe sync

# Preview sync without writing library.json
..\target\release\project-sync.exe sync --dry-run

# Remove entries whose folders were deleted
..\target\release\project-sync.exe sync --prune

# Validate library.json schema, group IDs, relative paths, and profiles
..\target\release\project-sync.exe validate

# List registered projects (human table or JSON)
..\target\release\project-sync.exe list
..\target\release\project-sync.exe list --group web-apps --json

# Launch the unified desktop GUI (Library view or directly in Bot Panel view)
..\target\release\project-library.exe
..\target\release\project-library.exe --view bots
```

## Conventions

- Place an empty `.libraryignore` file inside any non-project companion subfolder so `project-sync` skips it.
- Keep `relative_path` relative to `settings.root_dir` (`<group>\<project>`). Never store `.env` secrets or API keys inside `library.json`.
