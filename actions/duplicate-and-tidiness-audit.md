# Action: Read-Only Duplicate & Tidiness Audit

> **Summary:** Find duplicate files, empty folders and stale backups without deleting anything
> **Purpose:** Scan user folders read-only for exact duplicate files (BLAKE3), stale empty folders, stray 0-byte files, and leftover `.bak`/temp files, filter out developer/game false positives, and present a safe grouped `/plan` before touching a single file.
> **Default Mode:** Strictly read-only `/plan` — NEVER auto-deletes files during scanning.

---

## Quick Prompts (Copy & Paste)

### 1. Full Read-Only Duplicate & Tidiness Audit (Recommended — Plan First)
```text
/plan Follow %USERPROFILE%\.vibemaxxer\actions\duplicate-and-tidiness-audit.md. Run a read-only duplicate file, empty folder, empty file, and stale .bak scan across my user folders (excluding .git, node_modules, target, .venv, __pycache__), filter out game/app/project false positives, and produce a grouped plan without deleting anything.
```

### 2. Targeted Single-Folder Duplicate Scan
```text
/plan Follow %USERPROFILE%\.vibemaxxer\actions\duplicate-and-tidiness-audit.md on <TARGET_FOLDER> only. Find exact duplicate files and stale junk read-only, filter false positives, and give me a pickable Keep vs. Remove plan before touching anything.
```

---

## Agent Playbook (Instructions for the AI Agent)

### 1. Hard Safety Guardrails

- **Strictly Read-Only Scan First**: NEVER pass auto-delete flags (`-D`, `--delete`, etc.) to any scanner during discovery. Always review raw output, filter false positives, and obtain explicit group-by-group user approval via `/plan`.
- **Mandatory Scanner Exclusions**: Always exclude `.git`, `node_modules`, `target`, `.venv`, `venv`, `__pycache__`, `AppData`, `$RECYCLE.BIN`, and Windows system directories so developer build trees don't produce thousands of noisy false positives.
- **Mandatory False-Positive Filter (NEVER Propose Deleting)**:
  - **App & `.NET` Runtime DLLs**: Identical versioned + unversioned runtime pairs (e.g., `mscordaccore.dll` ↔ `mscordaccore_amd64_*.dll`).
  - **Game Engine Assets**: Repeated engine chunk/level files (e.g., Unity `level*.resS`, Mono config templates, game sprites/sounds).
  - **Active Game Save Backups**: Game safety backups such as `Documents\My Games\**\*.bak` (`.wld.bak`, `.plr.bak`, etc.).
  - **Project Sentinel & Marker Files**: Intentional 0-byte markers (`.libraryignore`, `.gitkeep`, `.extracted`, `__init__.py`, app state markers).
  - **Intentional Source/Asset Mirrors**: Deployed launcher copies vs. monorepo source, shared extension icon assets across tools, or distinct filenames intentionally sharing identical SVG/image bytes.
  - **Expected Empty Folders**: Project output folders (`models\`, `exports\`, `dist\`), game save/screenshot folders under `Documents\My Games\`, GPU capture directories, and any empty subfolder whose sibling/parent directory still holds active files (verify carefully before removing parent chains).
  - **Similar Images (`image` scan)**: Visually similar plots, charts, or UI screenshots are **visual-review-only** — NEVER schedule similar images for automated deletion.
- **Keep-One & Reference Verification**: Before recommending deletion of any duplicate copy, confirm which copy is actively referenced (by docs, HTML/Markdown links, build scripts, or primary save slots) and always preserve at least one verified copy.

---

### 2. Phase 1 — Read-Only Scanner Selection & Setup

Choose the cleanest available read-only scanner in this order:

1. **Local Cut-Down CLI (Preferred if available)**:
   - Check if a local `czkawka-lite-cli.exe` exists under `Vibecode-QOL\utils\` (or on `PATH`). If present, run it directly with zero external downloads.
2. **Portable Upstream Czkawka CLI (Fallback)**:
   - If no local scanner binary is installed, download the official portable Windows CLI (`windows_czkawka_cli.exe`) from `https://github.com/qarmin/czkawka/releases` strictly into the current session's scratch folder (Antigravity: `%USERPROFILE%\.gemini\antigravity\brain\<conversation-id>\scratch\`; Claude Code: the scratchpad directory it names).
   - Never drop temporary scanner binaries into project repos, `Downloads`, or `PATH`, and include cleanup of the temp binary + scan reports as **Group 4** in the `/plan`.

---

### 3. Phase 2 — Read-Only Scans & False-Positive Filtering

1. **Scope Directories**: Default to user folders (`Downloads`, `Documents`, `Desktop`, `Pictures`, `Videos`, `Music`) or the specific folder requested by the user.
2. **Run Read-Only Scans** (saving full raw reports to conversation `scratch\czkawka_*.txt`):
   - **Exact Duplicates** (`dup`, minimum file size `>= 8 KiB`, `BLAKE3` hash, excluding `.git`, `node_modules`, `target`, `.venv`, `venv`, `__pycache__`)
   - **Empty Folders** (`empty-folders`)
   - **Empty Files** (`empty-files`)
   - **Temporary / `.bak` Files** (`temp`)
   - **Similar Images** (`image`, optional — report for manual visual review only)
3. **Inspect & Filter Every Candidate**:
   - Separate real wasted space from excluded false positives.
   - Verify exact SHA-256/BLAKE3 hash equality before listing any duplicate pair.
   - Check `git ls-files` and project references (Markdown/HTML links, scripts) for any candidate inside a coding project so referenced docs/figures are preserved.
   - Note if an empty group folder inside `%USERPROFILE%\Downloads\Projects\` has stale entries in `library.json` (which can be pruned cleanly with `project-sync sync --prune`).

---

### 4. Phase 3 — Grouped Plan (`/plan`)

Present a clear implementation plan artifact (`RequestFeedback: true`) containing:

1. **Scan Summary Table**: Scan type, total raw hits, real reclaimable size, and honest verdict (if total real duplicates are small — e.g., `< 50 MB` after a big cache cleanup — state plainly that cleanup is purely for tidiness).
2. **Explicit Do-Not-Delete Exclusions**: List every false-positive class found in raw output so the user sees they are protected.
3. **Pickable Cleanup Groups**:
   - **Group 1 — Safest Tidiness**: Stale build staging folders (`dist\stage-*`), stale 0-byte PID lock files (e.g., `Videos\NVIDIA\.lock_*`), and superseded pre-migration `.bak` config backups.
   - **Group 2 — Reviewable Verified Duplicates (Pick Individually)**: Each group lists exact **Keep** path vs. **Remove** path(s), file size, and why the kept copy is primary.
   - **Group 3 — Stale Empty Folders & 0-Byte Stubs**: Confirmed orphaned empty directories and empty stray files (+ optional `project-sync sync --prune` if an empty library group is removed).
   - **Group 4 — Temporary Scanner Cleanup**: Remove `scratch\windows_czkawka_cli.exe` and temporary `czkawka_*.txt` reports once review/execution is finished (if portable fallback was used).
4. **Links to Raw Reports** in `scratch\` so the user can inspect full raw output if desired.

Wait for explicit group selection/approval before executing Phase 4.

---

### 5. Phase 4 — Approved Execution & Verification

1. Execute **ONLY** the user-approved groups:
   - Re-verify exact hash equality right before deleting any duplicate copy, and assert the kept copy exists and is non-empty.
   - Skip any locked `.lock_*` file gracefully (`-ErrorAction SilentlyContinue`).
   - Verify a directory is still strictly empty (`0` items including hidden files) before removing it.
2. **Re-Scan Verification**:
   - Re-run the read-only `dup` scan (before Group 4 removes a temporary scanner) to confirm approved duplicate groups are gone.
3. **Preserved Exclusions Check**:
   - Assert every key preserved binary, kept duplicate, sentinel marker (`.libraryignore`), and game save backup still exists intact.
4. **Library Sync Check (If Applicable)**:
   - If an empty `%USERPROFILE%\Downloads\Projects\<group>` folder was removed, run `project-sync sync --prune` and `project-sync validate` (confirm exit `0`).
5. **Temp Scanner Cleanup (Group 4, if approved)**:
   - Remove temporary scanner binary and scan reports from `scratch\`.
