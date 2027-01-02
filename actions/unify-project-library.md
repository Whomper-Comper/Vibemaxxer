# Action: Gather Projects into the Project Library

> **Summary:** Gather scattered coding projects into the shared projects folder, repair moved paths, and update library.json

Prompts to copy are in [README.md](./README.md).

## Agent Playbook

Take stock, show a plan, then move only what was approved, to `%USERPROFILE%\Downloads\Projects\<group>\<project>\`. To check only the list, compare the folders with `library.json`: missing or stale entries, apps without a launch profile, wrong ports or commands, companion folders without `.libraryignore`. Then propose the fixes and move nothing.

### 1. Limits

- **`Vibecode-QOL`** is never moved into the projects folder and never listed in `library.json`.
- **Personal things stay where they are**: downloads, drivers, installers, games, loose `.env` and recovery files, media, desktop shortcuts.
- **Never overwrite**: check `!(Test-Path $destination)` before every move, and never merge into an existing folder.
- **No push**, and no EXE build (`dyson`, `project-library`) unless the user approves it in the plan.
- **Secrets**: from MCP configs and project files, show only paths and the names of `env` keys, never values. Never edit `access-policy.toml` or `discord-bot/.env`.
- **Old experiments** go to `archive\` with `archived: true` and a profile that only opens the folder, never one that starts something.

### 2. Take stock (read-only)

1. **Projects**: look in `Downloads`, `Documents`, `Desktop` and other coding folders under `%USERPROFILE%`. Agents also remember folders: `%USERPROFILE%\.gemini\config\projects\*.json` (Antigravity) and the folder names in `%USERPROFILE%\.claude\projects\` (Claude Code). Note for each one: Git and its branch, `AGENTS.md` and `README.md`, and what it runs on (`Cargo.toml`, `package.json` with its lockfile, `pyproject.toml`, `requirements.txt`, `.venv`, a browser extension's `manifest.json`, `gradlew.bat`, own `.ps1` or `.cmd` launchers).
2. **MCP servers**: `%USERPROFILE%\.gemini\config\mcp_config.json`, `%USERPROFILE%\.gemini\antigravity\mcp_config.json`, and `mcpServers` in `%USERPROFILE%\.claude.json`. Show only name, `command`, `args`, `cwd`, `disabled` and the names of `env` keys.
3. **Running programs** with an `ExecutablePath` or `CommandLine` inside a folder to move (`Get-CimInstance Win32_Process`). An MCP server running from a `.venv` blocks the move.
4. **Paths that break**: every `.venv` or `venv` (its `Scripts\*.exe` and the `.pth` files of editable installs contain the old path), and absolute paths in launchers and configs (`*.ps1`, `*.cmd`, `*.bat`, `*.json`; skip `node_modules`, `.git`, `target`, `.venv`).
5. **Dyson**: does `dyson --help` work? If not, the plan must ask to build it.

### 3. Plan, then wait for approval

(Antigravity: a plan with `RequestFeedback: true`; Claude Code: plan mode.)

1. **Groups**. Add another one only for two or more projects that belong together:

   | Group | Holds |
   | :--- | :--- |
   | `ai` | AI trainers, agent harnesses, prompt and MCP tools, AI browser extensions |
   | `discord` | Discord bots, archivers, bridges |
   | `web-apps` | Next.js, SvelteKit, Vite or FastAPI apps, local dashboards |
   | `tools` | scrapers, Windows tools, command line tools, scanners |
   | `games` | game tools, servers and bots, Gradle and Java mods |
   | `archive` | inactive projects, old experiments, media projects, old notes |

2. **Moves**: target, source, group, how it starts, what needs repair.
3. **What the user should know**:
   - MCP servers and programs that must stop for a moment
   - each `.venv` that will be rebuilt
   - scripts whose absolute paths become relative
   - asset, note and archive folders that get an empty `.libraryignore`, so Dyson skips them
   - what stays untouched
   - old parent folders to remove once they are empty
   - an EXE build, if Dyson or the app is missing

### 4. Move and repair

1. Create the group folders.
2. Stop only the approved programs, right before moving their folder. Move with `Move-Item` on the same drive (instant, nothing is copied). If a folder cannot be moved, `magnetar locks <path>` names the programs holding it.
3. Repair:
   - **MCP configs**: update `command`, `args`, `cwd` and folder variables in the files from step 2, leave secrets as they are, and check that the JSON still parses.
   - **`.venv`**: rebuild it in place with the same Python version and the project's lockfile, requirements or `pip install -e .`.
   - **Scripts**: replace old absolute paths with `$PSScriptRoot`, `%~dp0` or `import.meta.dirname`.
   - **Agent files**: `dyson validate` lists projects with `AGENTS.md` but no `CLAUDE.md`. `dyson setup <folder>` adds it, and `t3.json`, without overwriting anything (`--dry-run` shows what it would write).
   - **Companion folders** without a program: an empty `.libraryignore`.
   - **Old parent folders**: remove one only if `(Get-ChildItem -LiteralPath $dir -Force | Measure-Object).Count -eq 0`.
4. Run `dyson sync` (`--prune` only if projects were removed on purpose). Set how each project starts with `dyson set-profile`: command, arguments, start folder, `--url`, and `--mode console`, `gui-window` or `open-folder`. When editing `library.json` by hand, write `library.json.tmp` and rename it. Then run `dyson validate`.
5. `vibemaxxer sync --dry-run` shows whether the rules and the `project-library` skill are installed for each agent.

### 5. Check and report

1. `dyson validate` exits 0, `dyson sync --dry-run` shows no unexpected additions or missing entries, and `Vibecode-QOL` is not listed.
2. In each moved repository, `git -C <path> rev-parse --is-inside-work-tree` says `true` and `git -C <path> rev-parse --abbrev-ref HEAD` names the same branch as before.
3. Each rebuilt `.venv` imports its packages (`<path>\.venv\Scripts\python.exe -c "import ..."`). Each MCP config parses, and each new `command` exists.
4. `Vibecode-QOL` and the excluded files are untouched.
5. Remind the user to open moved projects from their new path, and to start a new session (or reload the MCP servers) if an MCP path changed.
