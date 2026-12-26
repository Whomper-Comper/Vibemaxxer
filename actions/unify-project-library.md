# Action: Unify & Organize Projects into the Project Library

> **Summary:** Gather scattered coding projects into the shared projects folder, repair moved paths, and update library.json
> **Purpose:** Collect scattered coding projects across your PC into a single organized `%USERPROFILE%\Downloads\Projects\<group>\<project>\` workspace, repair moved `.venv`s, MCP configs, and hardcoded paths, and synchronize `library.json` for the native Rust launcher.
> **Default Mode:** Plan-first (`/plan`) — inventories all projects, locks, and path dependencies read-only before moving a single folder.

---

## Quick Prompts (Copy & Paste)

### 1. Full First-Time Unification & Organization (Recommended — Plan First)
```text
/plan Read my global AGENTS.md and follow %USERPROFILE%\.vibemaxxer\actions\unify-project-library.md. Inventory my scattered coding projects across Downloads, Documents, Desktop, and dev folders (excluding Vibecode-QOL and personal non-project files), propose a thematic grouping under %USERPROFILE%\Downloads\Projects\<group>\<project>\, list any MCP/venv/path repairs needed, and wait for my approval before moving anything.
```

### 2. Incremental Sweep (Move Newly Added Stray Projects)
```text
/plan Follow %USERPROFILE%\.vibemaxxer\actions\unify-project-library.md in incremental mode: check Downloads, Documents, and Desktop for any coding projects sitting outside %USERPROFILE%\Downloads\Projects (excluding Vibecode-QOL and personal downloads), propose where each belongs, and sync library.json after my approval.
```

### 3. Manifest & Launch Profile Audit (No Folder Moves)
```text
/plan Audit %USERPROFILE%\Downloads\Projects and library.json against %USERPROFILE%\.vibemaxxer\actions\unify-project-library.md: flag missing/stale entries, unprofiled apps, missing .libraryignore markers on companion folders, and incorrect ports/commands, then fix after my approval.
```

---

## Agent Playbook (Instructions for the AI Agent)

### 1. Hard Safety Guardrails & Exclusions

- **`Vibecode-QOL` Exclusion (Rule 16)**: Never move `Vibecode-QOL` into `%USERPROFILE%\Downloads\Projects` and never register `Vibecode-QOL` in `library.json`.
- **Non-Project Exclusion**: Leave personal downloads, drivers, standalone installers, games, loose `.env` / recovery files, media, and desktop shortcuts completely untouched.
- **No Overwrites**: Always verify `!(Test-Path $destination)` before moving any directory; never merge into or overwrite an existing target folder silently.
- **Rule 3 (EXE Build Gate)**: Do **not** compile `utils/project-library` (`cargo build --release` for `project-library.exe` / `project-sync`) unless the user explicitly approves that EXE build inside the `/plan`.
- **Rule 2 (No GitHub Push)**: Never push any repository during reorganization.
- **Rule 10 & Rule 14 (Secrets & Policy)**: When inspecting `mcp_config.json` or project files, **redact all env values** (log only env key names and binary/root paths). Never edit `access-policy.toml` or `discord-bot/.env`.
- **Legacy / Sensitive Archive Safety**: Never register legacy scratch/experimental archives as runnable profiles — keep them under `archive\` with `archived: true` and `OpenFolder` mode only.

---

### 2. Phase 1 — Read-Only Discovery & Dependency Audit

Run read-only PowerShell 5.1 checks to build a complete inventory before drafting the plan:

1. **Locate Candidate Project Roots**:
   - Check `%USERPROFILE%\Downloads`, `%USERPROFILE%\Documents`, `%USERPROFILE%\Desktop`, and any dedicated coding folder under `%USERPROFILE%`.
   - Find previously opened workspaces: `%USERPROFILE%\.gemini\config\projects\*.json` (Antigravity) and the folder names in `%USERPROFILE%\.claude\projects\` (Claude Code).
   - For each candidate folder, record: `.git` presence + current branch, `AGENTS.md` / `README.md`, runtime markers (`Cargo.toml`, `package.json` + lockfile `ant.lock` / `pnpm-lock.yaml` / `package-lock.json`, `pyproject.toml` / `requirements.txt` / `.venv`, `manifest.json` browser extensions, `gradlew.bat`, custom `.ps1`/`.cmd` launchers).
2. **Audit MCP Server & Process Locks (Env Redacted)**:
   - Inspect `%USERPROFILE%\.gemini\config\mcp_config.json` and `%USERPROFILE%\.gemini\antigravity\mcp_config.json` (Antigravity) and `mcpServers` in `%USERPROFILE%\.claude.json` (Claude Code) — print ONLY server names, `command`, `args`, `cwd`, `disabled`, and `env` **key names** (never values).
   - Check running processes (`Get-CimInstance Win32_Process`) whose `ExecutablePath` or `CommandLine` points inside any candidate project folder (e.g., an active Python MCP `.venv` holding a file lock on Windows).
3. **Detect Hardcoded Absolute Paths & Python `.venv`s**:
   - Identify every `.venv` / `venv` inside projects being moved — Windows `.venv\Scripts\*.exe` shims and editable install `.pth` files embed absolute paths and **will break after a move**.
   - Scan lightweight project launcher scripts (`*.ps1`, `*.cmd`, `*.bat`, `*.json` configs — skipping `node_modules`, `.git`, `target`, `.venv`) for hardcoded source folder paths.
4. **Check Launcher & Sync CLI Availability**:
   - Verify whether `%USERPROFILE%\.vibemaxxer\bin\project-sync` (or `Vibecode-QOL\utils\target\release\project-sync`) already exists. If not, note in the plan that Rule 3 confirmation is required to build it.

---

### 3. Phase 2 — Thematic Grouping & Move Map (`/plan`)

Present a clear implementation plan artifact (`RequestFeedback: true`) containing:

1. **Thematic Group Map** (standard defaults; add domain groups only when 2+ closely related repos belong together):

   | Group ID | Label | What Belongs Here |
   | :--- | :--- | :--- |
   | `ai` | AI & Agents | Local AI trainers, harnesses, prompts/MCP tools, AI browser extensions |
   | `discord` | Discord Bots & Tools | Standalone Discord bots, archivers, bridges |
   | `web-apps` | Web Apps | Next.js / SvelteKit / Vite / FastAPI / local dashboards |
   | `tools` | Utilities & Tools | Scrapers, Windows optimizers, CLI utilities, scanners |
   | `games` | Games & Mods | Game tooling, servers, game bots, Gradle/Java mods |
   | `archive` | Archive | Inactive repos, legacy experiments, media projects, loose historical notes |

2. **Complete Source → Target Move Table**:
   - Columns: `Target (%USERPROFILE%\Downloads\Projects\...)`, `Source Path`, `Group`, `Runtime / Launch Profile`, `Post-Move Repair Required`.
3. **Explicit User Review & Risk Callouts**:
   - Running MCP processes that must be briefly stopped so Windows releases `.venv` locks (plus reminder to reload MCP servers / open a new chat after moving).
   - Every Python `.venv` scheduled for clean in-place rebuild after the move.
   - Any hardcoded script paths to convert to relative (`$PSScriptRoot`, `%~dp0`, `import.meta.dirname`).
   - Non-runnable companion folders (assets, notes, archives) that will receive an empty `.libraryignore` marker so `project-sync` skips them cleanly.
   - Explicit list of excluded items staying untouched (`Vibecode-QOL`, personal files, games, drivers, loose `.env`/recovery files).
   - Leftover parent wrapper folders that will be removed **only** after confirming `0` remaining items (including hidden files).
   - Rule 3 build confirmation if `project-library.exe` / `project-sync` needs compiling.

Wait for explicit user approval before executing Phase 3.

---

### 4. Phase 3 — Atomic Execution & Post-Move Repair

1. **Create Group Directories**:
   - Create `%USERPROFILE%\Downloads\Projects\<group>\` for each approved group.
2. **Release Approved Process Locks & Perform Atomic Moves**:
   - If a folder cannot be moved, `magnetar locks <path>` names the programs holding it.
   - Stop only the explicitly approved locked MCP/project processes immediately before moving their folder.
   - Move each approved project via `Move-Item` on the same NTFS volume (instant atomic directory rename, zero multi-GB copies), checking destination availability first.
3. **Post-Move Repairs**:
   - **MCP Config**: Update moved server `command`, `args`, `cwd`, and root env paths in `%USERPROFILE%\.gemini\config\mcp_config.json` and `%USERPROFILE%\.claude.json` (preserving all secrets untouched) and validate JSON parsing.
   - **Python `.venv` Rebuilds**: Recreate broken `.venv`s in place using the project's matching Python interpreter and lockfile/requirements/editable install (`pip install -e .` or requirements file) so shims and `.pth` files point to the new path.
   - **Relative Script Paths**: Replace hardcoded old paths in approved `.ps1` / `.cmd` / helper scripts with `$PSScriptRoot`, `%~dp0`, or `import.meta.dirname`.
   - **Instructions for Both Agents**: Where a project has `AGENTS.md` but no `CLAUDE.md`, add a `CLAUDE.md` containing only `@AGENTS.md` (`project-sync validate` lists them).
   - **Companion Markers**: Create empty `.libraryignore` files in non-runnable companion asset/notes subfolders.
   - **Empty Wrapper Cleanup**: Remove old parent wrapper folders **only** if `(Get-ChildItem -LiteralPath $dir -Force | Measure-Object).Count -eq 0`.
4. **Sync & Seed `library.json`**:
   - Run `project-sync sync` (or `sync --prune` only when projects were intentionally removed).
   - Configure accurate launch profiles (commands, args, `cwd_subpath`, localhost `url`, `mode`: `console` / `gui_window` / `open_folder`, `settings.browser_exe` defaulting to `C:\Program Files\Mozilla Firefox\firefox.exe`) via `project-sync set-profile` or atomic write (`library.json.tmp` → rename).
   - Run `project-sync validate`.
5. **Sync Global Rules (If Needed)**:
   - Confirm Rule 16 and the `project-library` skill are installed for each agent (`vibemaxxer sync --dry-run`).

---

### 5. Phase 4 — Mandatory Verification

Run and report the exact pass/fail outcome of every check:

1. **Manifest Validation**:
   - `project-sync validate` exits `0`.
   - `project-sync sync --dry-run` exits `0` with `0` unexpected additions or missing entries.
   - Confirm every non-missing entry resolves to an existing directory under `%USERPROFILE%\Downloads\Projects` and `Vibecode-QOL` is absent.
2. **Git Repository Integrity**:
   - For every moved Git repo, run `git -C <moved_path> rev-parse --is-inside-work-tree` and `git -C <moved_path> rev-parse --abbrev-ref HEAD` — confirm `true` with original branches preserved.
3. **Python `.venv` & MCP Health**:
   - Run an import smoke check (`<moved_path>\.venv\Scripts\python.exe -c "import ..."`) on every rebuilt `.venv`.
   - Parse each edited MCP config as valid JSON and verify every updated `command` path exists on disk.
4. **Exclusion Integrity**:
   - Confirm `Vibecode-QOL` and excluded personal folders/files remain untouched.
5. **User Follow-Up Reminder**:
   - If any MCP server path changed, remind the user to start a new session in their agent or reload MCP servers so it reconnects at the new location.
