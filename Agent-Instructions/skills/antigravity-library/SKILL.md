---
name: antigravity-library
description: >-
  Sync %USERPROFILE%\Downloads\Antigravity and library.json on project create,
  move, rename, delete, or port/command changes, or unify scattered projects.
---

# Antigravity Project Library Sync

All local projects (excluding `Vibecode-QOL`) live in `%USERPROFILE%\Downloads\Antigravity\<group>\<project>\` backed by `%USERPROFILE%\Downloads\Antigravity\library.json` and the native launcher (`antigravity-library`).

## Thematic Groups
Default groups: `ai` (AI/agents), `discord` (bots/bridges), `web-apps` (local web dashboards), `tools` (utilities/scanners), `games` (mods/servers), `archive` (inactive/experiments). Any extra top-level folder is auto-registered by `antigravity-sync sync`.

## Sync CLI (`antigravity-sync`)
Invoke `antigravity-sync` on PATH (fallback: `%USERPROFILE%\Downloads\Antigravity\launcher\target\release\antigravity-sync.exe` or `cargo run --quiet --manifest-path "%USERPROFILE%\Downloads\Vibecode-QOL\utils\antigravity-launcher\Cargo.toml" --bin antigravity-sync --`):

```powershell
antigravity-sync sync                     # Non-destructive scan; preserves custom profiles
antigravity-sync sync --prune             # Remove intentionally deleted folders
antigravity-sync sync --dry-run           # Preview without writing library.json
antigravity-sync validate                 # Verify schema, IDs, relative paths & profiles
antigravity-sync list --json              # Compact JSON (--group <id>, --pretty optional)
antigravity-sync set-profile --id "web-apps/my-app" --name "Dev" --cmd "ant" --args "dev" --url "http://localhost:3000" --mode console --make-default
```

## Guards & Conventions
- **Companion folders**: Add empty `.libraryignore` inside non-runnable asset/notes subfolders so `sync` skips them.
- **Relative paths only**: Entries store `relative_path` under `settings.root_dir`; `settings.browser_exe` defaults to Firefox (`C:\Program Files\Mozilla Firefox\firefox.exe`).
- **Hard exclusions**: Never move `Vibecode-QOL` into `Downloads\Antigravity`, register `Vibecode-QOL` in `library.json`, or store secrets/tokens in `library.json`.
- **Atomic writes**: Write temp + rename if editing directly, then run `antigravity-sync validate` (GUI hot-reloads in ~1s).

## Full Initial Unification
When unifying scattered folders or repairing moved `.venv`/`mcp_config.json`/hardcoded paths:
1. Default to **plan-first (`/plan`)** — inventory read-only and get approval before moving folders or building EXEs (Rule 3).
2. Read `%USERPROFILE%\.gemini\config\actions\unify-antigravity-library.md` (fallback: `Vibecode-QOL\actions\unify-antigravity-library.md`).
3. Exclude `Vibecode-QOL` & personal files, redact MCP secrets, rebuild moved `.venv`s, and verify with `antigravity-sync validate` + `pharos doctor --scan-library --json`.
