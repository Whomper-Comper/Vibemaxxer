---
name: project-library
description: >-
  Sync %USERPROFILE%\Downloads\Projects and library.json on project create,
  move, rename, delete, or port/command changes, or unify scattered projects.
---

# Project Library Sync

Every coding agent on this computer shares one projects folder. All local projects (excluding `Vibecode-QOL`) live in `%USERPROFILE%\Downloads\Projects\<group>\<project>\` backed by `%USERPROFILE%\Downloads\Projects\library.json` and the native launcher (`project-library`). Tools find the folder through `VIBEMAXXER_PROJECTS_DIR`, then `ANTIGRAVITY_ROOT`, then `Downloads\Projects`, then the old `Downloads\Antigravity`.

## Thematic Groups
Default groups: `ai` (AI/agents), `discord` (bots/bridges), `web-apps` (local web dashboards), `tools` (utilities/scanners), `games` (mods/servers), `archive` (inactive/experiments). Any extra top-level folder is auto-registered by `project-sync sync`.

## Sync CLI (`project-sync`)
Invoke `project-sync` on PATH (fallback: `%USERPROFILE%\.vibemaxxer\bin\project-sync.exe` or `cargo run --quiet --manifest-path "%USERPROFILE%\Downloads\Vibecode-QOL\utils\project-library\Cargo.toml" --bin project-sync --`):

```powershell
project-sync sync                     # Non-destructive scan; preserves custom profiles
project-sync sync --prune             # Remove intentionally deleted folders
project-sync sync --dry-run           # Preview without writing library.json
project-sync validate                     # Verify schema, IDs, relative paths & profiles
project-sync list --json              # Compact JSON (--group <id>, --pretty optional)
project-sync relocate --to "D:\Projects" --dry-run  # Move the whole folder, leaving a link at the old path
project-sync set-profile --id "web-apps/my-app" --name "Dev" --cmd "ant" --args "dev" --url "http://localhost:3000" --mode console --make-default
```

## Guards & Conventions
- **Companion folders**: Add empty `.libraryignore` inside non-runnable asset/notes subfolders so `sync` skips them.
- **Relative paths only**: Entries store `relative_path` under `settings.root_dir`; `settings.browser_exe` defaults to Firefox (`C:\Program Files\Mozilla Firefox\firefox.exe`).
- **Hard exclusions**: Never move `Vibecode-QOL` into `Downloads\Projects`, register `Vibecode-QOL` in `library.json`, or store secrets/tokens in `library.json`.
- **Atomic writes**: Write temp + rename if editing directly, then run `project-sync validate` (GUI hot-reloads in ~1s).

## Full Initial Unification
When unifying scattered folders or repairing moved `.venv`/`mcp_config.json`/hardcoded paths:
1. Default to **plan-first (`/plan`)** — inventory read-only and get approval before moving folders or building EXEs (Rule 3).
2. Read `%USERPROFILE%\.vibemaxxer\actions\unify-project-library.md` (fallback: `Vibecode-QOL\actions\unify-project-library.md`).
3. Exclude `Vibecode-QOL` & personal files, redact MCP secrets, rebuild moved `.venv`s, and verify with `project-sync validate` + `pharos doctor --scan-library --json`.
