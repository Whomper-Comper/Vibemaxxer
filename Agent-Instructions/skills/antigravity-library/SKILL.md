---
name: antigravity-library
description: Keep the unified %USERPROFILE%\Downloads\Antigravity project library and library.json synced whenever projects are created, moved, renamed, removed, or have launch commands or ports changed, and guide full initial unification/organization of scattered projects into Downloads\Antigravity.
---

# Antigravity Project Library Sync

All local coding and Antigravity projects (excluding `Vibecode-QOL`) live inside `%USERPROFILE%\Downloads\Antigravity\<group>\<project>\` and are launched through the native Rust launcher (`%USERPROFILE%\Downloads\Antigravity\AntigravityLibrary.exe`) backed by `%USERPROFILE%\Downloads\Antigravity\library.json`.

## Thematic Groups

Default groups discovered and organized by the launcher (any additional top-level group folder under `%USERPROFILE%\Downloads\Antigravity\` is registered automatically by `antigravity-sync.exe sync`):

| Group ID | Label | Purpose |
| :--- | :--- | :--- |
| `ai` | AI & Agents | Local AI trainers, harnesses, and AI browser extensions |
| `discord` | Discord Bots & Tools | Standalone Discord bots, archivers, and bridges |
| `web-apps` | Web Apps | Local web dashboards, Next.js / SvelteKit / FastAPI apps |
| `tools` | Utilities & Tools | Scanners, Windows optimizers, and local developer utilities |
| `games` | Games & Mods | Game tooling, servers, bots, and Gradle/Java mods |
| `archive` | Archive | Legacy scripts, experiments, media projects, and inactive repos |

## Sync CLI (`antigravity-sync.exe`)

Binary path: `%USERPROFILE%\Downloads\Antigravity\launcher\target\release\antigravity-sync.exe`

```powershell
# Non-destructive scan: adds new folders, clears stale missing flags, preserves custom profiles
antigravity-sync.exe sync

# Remove entries whose folders were intentionally deleted
antigravity-sync.exe sync --prune

# Preview changes without writing library.json
antigravity-sync.exe sync --dry-run

# Validate schema, group IDs, relative paths, and profiles
antigravity-sync.exe validate

# List all registered entries (or filter by group / JSON)
antigravity-sync.exe list
antigravity-sync.exe list --group web-apps --json

# Add or update a launch profile on an entry
antigravity-sync.exe set-profile `
  --id "web-apps/my-app" `
  --name "Dev Server" `
  --cmd "ant" `
  --args "dev" `
  --url "http://localhost:3000" `
  --mode console `
  --make-default
```

## Non-Runnable Companion Folders

Place an empty `.libraryignore` file inside any subfolder under `<group>\` that is a companion asset/notes directory rather than a standalone project so `antigravity-sync.exe sync` skips it cleanly.

## `library.json` Conventions & Guards

- **Relative paths only**: Store `relative_path` relative to `settings.root_dir` (`<group>\<project>`), never absolute paths inside `entries`.
- **Browser default**: `settings.browser_exe` defaults to `C:\Program Files\Mozilla Firefox\firefox.exe` (Rule 12).
- **Hard exclusions**: Never move `Vibecode-QOL` into `Downloads\Antigravity`, never add `Vibecode-QOL` to `library.json`, and never store `.env` secrets, API keys, or tokens in `library.json`.
- **Atomic writes**: When editing `library.json` programmatically, write a temp file and rename, then run `antigravity-sync.exe validate`. The running GUI hot-reloads `library.json` automatically within ~1 second.

## Full Initial Unification & Organization

When the user asks to collect/unify scattered projects across their machine into `%USERPROFILE%\Downloads\Antigravity\<group>\`, migrate stray project folders, or repair broken `.venv` / `mcp_config.json` / hardcoded script paths:

1. Default to **plan-first (`/plan`)** — inventory read-only and get explicit approval before moving folders or compiling any launcher binaries (Rule 3).
2. Read and follow the full playbook + prompts at `%USERPROFILE%\.gemini\config\actions\unify-antigravity-library.md` (fallback: `Vibecode-QOL\actions\unify-antigravity-library.md`).
3. Always exclude `Vibecode-QOL` and non-project personal files, redact env values when inspecting `mcp_config.json`, rebuild moved Python `.venv`s, and verify Git repos + `antigravity-sync.exe validate` afterward.
