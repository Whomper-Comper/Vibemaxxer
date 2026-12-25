# Action: Clean Up Computer, Dev Caches & Agent Data

> **Summary:** Free disk space from build output, developer caches and old agent data, keeping release EXEs and chats
> **Purpose:** Safely reclaim gigabytes of disk space on Windows across project build artifacts (preserving all compiled release `.exe`s), developer & Windows caches, coding agents (`%USERPROFILE%\.gemini`, `%USERPROFILE%\.claude`) chat media/scratch/backups/worktrees, and optional unused local AI models — without snooping into personal files or breaking active projects.
> **Default Mode:** Plan-first (`/plan`) — measures sizes read-only and splits candidates into Tier 1 (zero-risk), Tier 2 (opt-in with trade-offs), and Tier 3 (informational only) before deleting anything.

---

## Quick Prompts (Copy & Paste)

### 1. Full Quick Disk & Agent Data Cleanup (Recommended — Plan First)
```text
/plan Follow %USERPROFILE%\.vibemaxxer\actions\clean-computer-and-agents.md. Scan project build artifacts, standard Windows/dev caches, and %USERPROFILE%\.gemini / %USERPROFILE%\.claude bloat without snooping into personal files. Preserve all compiled release .exes, Git repos, .md plans, and transcripts, and give me a tiered cleanup plan before deleting anything.
```

### 2. Antigravity (`~/.gemini`) Cleanup Only
```text
/plan Follow %USERPROFILE%\.vibemaxxer\actions\clean-computer-and-agents.md (Antigravity ~/.gemini pass only). Measure brain temp media, scratch folders, old browser recordings, stale legacy backups, and orphaned worktrees while strictly preserving the active chat, all .md plans/walkthroughs, .jsonl transcripts, conversations/, config/, and AGENTS.md.
```

### 3. Surgical Dev Build Artifacts & Caches Only
```text
/plan Follow %USERPROFILE%\.vibemaxxer\actions\clean-computer-and-agents.md (Tier 1 dev caches & surgical build artifacts only). Clean Rust target\debug and intermediate target\release artifacts while preserving every target\release\*.exe, plus .next/dist caches, pip/npm/pnpm/Cargo caches, CrashDumps, and unlocked Temp files.
```

### 4. Local AI Models & GPU Stack Cleanup (Cloud / Colab Migration)
```text
/plan Follow %USERPROFILE%\.vibemaxxer\actions\clean-computer-and-agents.md and also audit cached local AI/speech models (%USERPROFILE%\.cache\whisper, huggingface, torch, ollama) and heavy local GPU Python packages I no longer need now that I train in the cloud/Colab — while preserving all project datasets, SQLite catalogs, MCP servers, and export scripts.
```

---

## Agent Playbook (Instructions for the AI Agent)

### 1. Hard Safety Guardrails & Exclusions

- **Surgical Release `.exe` Preservation (Rule 3 & Rule 16)**:
  - **NEVER** run blanket `cargo clean` or delete `target\release\*.exe` on projects with compiled launchers/tools (e.g., `project-sync.exe`, `project-library.exe`, `local-bot-panel.exe`, or active CLI tools).
  - Instead, clean **surgically**: remove `target\debug\` and ONLY intermediate release directories/files (`target\release\{deps, build, incremental, .fingerprint}`, `target\release\*.pdb`, `target\release\*.rlib`, `target\release\*.d`) while verifying every final `target\release\*.exe` remains intact.
- **Hard `%USERPROFILE%\.gemini` Protections**:
  - **NEVER** delete:
    - The currently active conversation directory (`%USERPROFILE%\.gemini\antigravity\brain\<current-conversation-id>\`)
    - Any `.md` implementation plans, walkthroughs, or `.jsonl` transcripts in `brain\` (these are tiny — usually only a few MB across 100+ chats)
    - `%USERPROFILE%\.gemini\antigravity\conversations\` and `conversation_summaries.db`
    - `%USERPROFILE%\.gemini\antigravity\mcp\` and `bin\`
    - `%USERPROFILE%\.gemini\config\`, `%USERPROFILE%\.gemini\AGENTS.md`, skills, plugins, hooks, or actions
- **Hard `%USERPROFILE%\.claude` Protections**:
  - **NEVER** delete `projects\` (transcripts and memory), `plans\`, `settings.json`, `CLAUDE.md`, `skills\`, `commands\`, `plugins\`, or `%USERPROFILE%\.claude.json`.
  - Only old `vibemaxxer-backups\` folders are cleanup candidates (Tier 2); keep the newest one.
- **Windows Junction & Symlink Loop Protection**:
  - **NEVER** recurse blindly into or delete Windows compatibility junctions (`AppData\Local\Application Data`, localized equivalents such as `AppData\Local\Dados de Aplicativos`, or any directory carrying `FileAttributes::ReparsePoint`). Always skip `ReparsePoint` folders during recursive scans and deletions.
- **Git & Orphaned Worktree Safety (Rule 2)**:
  - Before proposing deletion of project-level test/spike folders (e.g., `.superpowers\`, `baseline-tests.log`, `dist\stage-*`), verify they are **untracked** via `git ls-files`. Never delete tracked source/test files.
  - For orphaned worktrees under `%USERPROFILE%\.gemini\antigravity\worktrees\`:
    1. Check for uncommitted/untracked edits inside the worktree.
    2. Check whether its `HEAD` commit exists in the parent repository.
    3. Only propose full removal + `git worktree prune` if **both** clean AND already merged/present in the parent repo. If unmerged commits or local edits exist, **never delete source files** — offer removing only `node_modules\` (or `target\debug\`) inside it and report the unmerged branch.
- **Privacy & Source Code Boundaries (Rule 10 & Rule 14)**:
  - Stay focused on known cache, build, `~/.gemini` and `~/.claude` directories — do **not** snoop through personal documents, photos, or downloads.
  - Never delete `.git\`, source files, `.env`, `access-policy.toml`, SQLite databases, datasets, or user configs.

---

### 2. Phase 1 — Read-Only Measurement & Audit

Fast path: run `magnetar audit --scope all --json` for parallel, junction-safe measurement of repo surgical builds, dev caches, and `~/.gemini` bloat (plus `pharos tokens .` to check brain/prompt overhead). Supplement with PowerShell 5.1 for Recycle Bin / AI model caches:

1. **Baseline Drive Usage**:
   ```powershell
   Get-PSDrive -PSProvider FileSystem | Select-Object Name, @{N='UsedGB';E={[math]::Round($_.Used/1GB,2)}}, @{N='FreeGB';E={[math]::Round($_.Free/1GB,2)}}, @{N='TotalGB';E={[math]::Round(($_.Used+$_.Free)/1GB,2)}} | Format-Table -AutoSize
   ```
2. **Project Build Artifacts (`Vibecode-QOL` & `%USERPROFILE%\Downloads\Projects`)**:
   - Measure `target` (split by `debug\` vs `release\` intermediates vs `release\*.exe`), `.next`, `.nuxt`, `dist\stage-*`, `__pycache__`, and duplicate project-local toolchains (`.tools\`).
   - Also check for superseded backup executables (e.g., `*.prev*.exe`) while confirming the active `.exe` is untouched.
3. **Standard Windows & Developer Caches**:
   - Measure: `%LOCALAPPDATA%\pip\cache`, `%LOCALAPPDATA%\uv`, `%LOCALAPPDATA%\npm-cache`, `%APPDATA%\npm-cache`, `%LOCALAPPDATA%\pnpm`, `%LOCALAPPDATA%\Yarn`, `%USERPROFILE%\.cargo\registry`, `%LOCALAPPDATA%\CrashDumps`, `%LOCALAPPDATA%\Temp`, `%LOCALAPPDATA%\NVIDIA\DXCache`, `%LOCALAPPDATA%\D3DSCache`, stale installer/update staging dirs (e.g., `NVIDIA Corporation\GeforceNowInstallerFiles` / `*_tempNew`), and Recycle Bin item count + size (via `Shell.Application` namespace `10`).
   - Note: If the user ran a third-party duplicate finder (like SysManager) on the whole drive, warn against blind whole-drive duplicate deletion — on developer machines most matches are identical Rust crate files, `node_modules`, or Python stdlib files, which surgical build cleanup handles far more safely.
4. **Antigravity (`%USERPROFILE%\.gemini`) Breakdown**:
   - Measure separately (excluding the active conversation ID):
     - `antigravity\brain\*\.tempmediaStorage\`
     - `antigravity\brain\*\scratch\`
     - Old media files (`.png`, `.jpg`, `.jpeg`, `.webp`, `.webm`, `.mp4`) inside `antigravity\brain\*`
     - Compare against total `.md` plans size so the user sees plans are tiny and kept safely
     - `antigravity\browser_recordings\` and `antigravity\scratch\`
     - `antigravity\worktrees\` (check parent repo status & unmerged commits for each)
     - Dated legacy directories at `%USERPROFILE%\.gemini\` root (e.g., `antigravity-backup`, `antigravity-ide`, `antigravity-browser-profile`) with exact `LastWriteTime`
5. **Claude Code (`%USERPROFILE%\.claude`) Breakdown**:
   - Measure `vibemaxxer-backups\` and report the size of `projects\` for information only.
6. **Optional AI Model & Local GPU Stack (Only When Relevant / Requested)**:
   - Measure `%USERPROFILE%\.cache\whisper`, `%USERPROFILE%\.cache\huggingface`, `%USERPROFILE%\.cache\torch`, and check heavy global Python GPU packages (`torch`, `torchaudio`, `transformers`, `openai-whisper`, `faster-whisper`, etc.) while mapping which local `.venv`s, catalogs, or MCP servers must stay intact.

---

### 3. Phase 2 — Tiered Cleanup Plan (`/plan`)

Present a clear `/plan` artifact (`RequestFeedback: true`) grouped into three strict tiers:

- **Tier 1 — Zero-Risk Defaults (Exact MB/GB per target)**:
  - Surgical Rust `target\debug\` + intermediate `target\release\{deps, build, incremental, .fingerprint, *.pdb, *.rlib}` (explicitly listing every preserved `*.exe`).
  - Regeneratable framework build caches (`.next\`, `__pycache__\`, etc.).
  - `pip\cache`, `npm-cache`, `CrashDumps\*.dmp`, unlocked `AppData\Local\Temp` items.
- **Tier 2 — Optional Safe Picks (Require Explicit User Selection, Stating Exact Trade-Off)**:
  - **Recycle Bin**: permanent removal of already-trashed items.
  - **GPU Shader Caches (`DXCache` / `D3DSCache`)**: rebuilds automatically; brief one-time stutter on next game launch.
  - **Cargo crate registry + `pnpm store prune`**: Cargo re-downloads crate tarballs on next compile; `pnpm store prune` removes only unreferenced store packages.
  - **Duplicate local toolchains (`.tools\`) & `*.prev*.exe` backups**: confirm system toolchain / active `.exe` covers them.
  - **Past Antigravity chat media, scratch & recordings**: old chats lose embedded screenshots/videos while all text, `.md` plans, and `.jsonl` transcripts stay intact.
  - **Stale legacy Antigravity backup/profile folders**: cite exact `LastWriteTime` and confirm permanent removal.
  - **Untracked project spike/test leftovers & verified-merged orphaned worktrees**: cite `git ls-files` and commit verification results.
  - **Local AI model caches & GPU Python packages**: only if user confirms moving to cloud/Colab (explicitly listing preserved datasets/DBs/MCPs).
- **Tier 3 — Informational Only (NEVER Modified)**:
  - Large user folders, games, archives, `.git\` histories, training datasets, and admin-owned `C:\Windows\SoftwareDistribution\Download\` (suggest Windows Disk Cleanup if they want system caches cleared).

Wait for explicit user approval (and Tier 2 choices) before executing Phase 3.

---

### 4. Phase 3 — Safe Execution

1. Execute Tier 1 + ONLY the user-approved Tier 2 items (prefer `magnetar clean --scope all --tier1 [--gemini-media ...] --json`, previewing with `--dry-run` first).
2. When deleting `Temp` or GPU shader caches, iterate top-level items with `-ErrorAction SilentlyContinue` so locked in-use files are cleanly skipped (report deleted count + skipped count).
3. Use native prune commands where available:
   - `pnpm.cmd store prune` (if `pnpm` is installed)
   - `Clear-RecycleBin -Force` (only if approved)
   - `git worktree remove <path>` (never `--force`) + `git worktree prune` (only for verified-clean, verified-merged worktrees)
4. For Python `.venv`/global uninstalls (if approved), uninstall ONLY the approved GPU/STT packages and verify remaining project `.venv` imports afterward.
5. **Optional Pass 3**: If the user also wants to hunt exact duplicate files, empty folders, or stale `.bak` files after freeing build/cache space, chain into `%USERPROFILE%\.vibemaxxer\actions\duplicate-and-tidiness-audit.md`.

---

### 5. Phase 4 — Mandatory Verification

Run and report exact before/after proof:

1. **Drive Space Delta**: Re-run `Get-PSDrive C` and report `Start Free GB -> Final Free GB` and total `+GB` reclaimed.
2. **Preserved Binary Check**: Confirm every preserved `target\release\*.exe` exists and has size `> 0`.
3. **`~/.gemini` Integrity Check**: Confirm `config\`, `AGENTS.md`, `antigravity\conversations\`, `conversation_summaries.db`, and the active conversation folder are intact, plus report new total size of `%USERPROFILE%\.gemini`.
4. **Library & Repo Health**:
   - Run `project-sync validate` (if present) and confirm exit `0`.
   - Run `git status -s` in active workspaces (e.g., `Vibecode-QOL`) to confirm zero tracked files were touched.
   - If any Python packages were uninstalled, run an import smoke test on affected local `.venv`s (e.g., MCP servers / web GUIs).
