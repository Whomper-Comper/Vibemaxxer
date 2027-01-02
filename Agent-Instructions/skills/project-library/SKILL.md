---
name: project-library
description: >-
  Keep library.json current with dyson: project created, moved, renamed, deleted, new port
  or command. Also gathers scattered projects.
---

# Project Library

Every coding agent here shares one projects folder: `%USERPROFILE%\Downloads\Projects\<group>\<project>\`. Its `library.json` lists the projects for the Project Library app. The tools look for the folder in `VIBEMAXXER_PROJECTS_DIR`, then `ANTIGRAVITY_ROOT`, then `Downloads\Projects`, then the old `Downloads\Antigravity`.

Groups: `ai` (agents), `discord` (bots, bridges), `web-apps` (local web apps), `tools` (utilities, scanners), `games` (mods, servers), `archive` (inactive, experiments). `dyson sync` adds any other top-level folder as a group.

## Commands

```powershell
dyson setup                    # new project: adds missing AGENTS.md, CLAUDE.md, t3.json; overwrites nothing
dyson sync                     # reads the folders into library.json and keeps your launch profiles
dyson sync --dry-run           # preview
dyson sync --prune             # also drops projects that were deleted on purpose
dyson validate                 # run it after every change
dyson list --group tools
dyson set-profile --id "web-apps/my-app" --name "Dev" --cmd "ant" --args "dev" --url "http://localhost:3000" --mode console --make-default
dyson relocate --to "D:\Projects" --dry-run    # moves the whole folder and leaves a link at the old path
```

Not installed? `cargo run --quiet --manifest-path "$env:USERPROFILE\Downloads\Vibecode-QOL\utils\project-library\Cargo.toml" --bin dyson -- <arguments>`

After `dyson setup`, complete the drafted `AGENTS.md`. Tell the user that T3 Code offers the commands from `t3.json` in the project's action menu under "From t3.json", one click each.

## Rules

- Never move `Vibecode-QOL` into the projects folder or list it in `library.json`, and never store secrets or tokens there.
- An empty `.libraryignore` in an asset or notes folder makes `sync` skip it.
- Entries hold a `relative_path` below `settings.root_dir`, never an absolute path. `settings.browser_exe` is Firefox unless changed.
- Editing `library.json` by hand: write a temporary file, rename it, then run `dyson validate`. The app reloads within a second.

## Gathering scattered projects

Plan first (`/plan`): take stock read-only and get approval before moving folders or building EXEs. Follow `%USERPROFILE%\.vibemaxxer\actions\unify-project-library.md` (otherwise `Vibecode-QOL\actions\`). Leave out `Vibecode-QOL` and personal files, hide secrets from MCP configs, rebuild each moved `.venv`, and check with `dyson validate` and `pharos doctor --scan-library`.
