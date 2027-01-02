# Action: Duplicate & Tidiness Audit

> **Summary:** Find duplicate files, empty folders and stale backups without deleting anything

Prompts to copy are in [README.md](./README.md).

## Agent Playbook

Scan, filter out false alarms, let the user pick groups, then remove only those.

### 1. Limits

- **Scans never delete**: never pass a delete flag (`-D`, `--delete`) to a scanner.
- **Always exclude** `.git`, `node_modules`, `target`, `.venv`, `venv`, `__pycache__`, `AppData`, `$RECYCLE.BIN` and Windows' own folders.
- **Keep one**: find out which copy is in use (docs, HTML and Markdown links, build scripts, the main save slot) and always keep at least one checked copy.
- **Never propose**:
  - runtime files that exist with and without a version in the name (`mscordaccore.dll`, `mscordaccore_amd64_*.dll`);
  - repeated game files (Unity `level*.resS`, Mono config templates, sprites, sounds);
  - game save backups (`Documents\My Games\**\*.bak`, such as `.wld.bak` and `.plr.bak`);
  - empty marker files (`.libraryignore`, `.gitkeep`, `.extracted`, `__init__.py`, state markers of programs);
  - intended copies: an installed launcher next to its source, icons shared by several tools, different names for the same picture;
  - folders that are expected to be empty: project output (`models\`, `exports\`, `dist\`), saves and screenshots under `Documents\My Games\`, graphics capture folders, and empty folders whose neighbours or parent are in use;
  - similar images: plots, charts and screenshots look alike. Show them for a look only.

### 2. Scan (read-only)

1. **Scanner**: use `czkawka-lite-cli` (on `PATH`, or in `Vibecode-QOL\utils\target\release\`). It cannot delete, leaves out the folders above (except `C:\Windows`, so never scan a whole drive) and skips most marker, runtime and save files.
   Only without it, download the official portable `windows_czkawka_cli.exe` from `https://github.com/qarmin/czkawka/releases` into this session's scratch folder (Antigravity: `%USERPROFILE%\.gemini\antigravity\brain\<conversation-id>\scratch\`; Claude Code: the scratchpad folder it names), never into a project, `Downloads` or `PATH`. Pass the exclusions yourself, and plan its removal (group 4).
2. **Folders**: what the user named, otherwise `Downloads`, `Documents`, `Desktop`, `Pictures`, `Videos` and `Music`. `--dir` can be repeated.
3. **Scans**: save each report in the scratch folder. The same text also goes to the screen, so hide it and read the file in parts:
   ```powershell
   czkawka-lite-cli scan dup --dir "$env:USERPROFILE\Downloads" --out "<scratch>\czkawka_dup.txt" | Out-Null
   ```
   `dup` finds files with the same content from 8 KB up. Repeat with `empty-folders`, `empty-files` and `temp` (`.bak` and temporary files). Similar images need the portable scanner (`image`) and are optional.
4. **Check every candidate**: the hashes are equal, and inside a coding project neither `git ls-files` nor a link or script refers to it. An empty group folder in `Downloads\Projects\` may still be listed in `library.json`; `dyson sync --prune` removes such entries.

### 3. Plan, then wait for approval

(Antigravity: a plan with `RequestFeedback: true`; Claude Code: plan mode.)

1. A table: scan, raw finds, space that can really be freed, and an honest verdict. Under about 50 MB, say that this is only about tidiness.
2. The false alarms that were found and stay protected.
3. Groups to choose from:
   - **Group 1, safest**: old build staging folders (`dist\stage-*`), stale 0-byte lock files (such as `Videos\NVIDIA\.lock_*`), replaced `.bak` configs.
   - **Group 2, checked duplicates, picked one by one**: the path to keep, the paths to remove, the size, and why the kept copy is the main one.
   - **Group 3**: abandoned empty folders and stray 0-byte files, plus `dyson sync --prune` if an empty group folder goes.
   - **Group 4**: the downloaded scanner and its reports.
4. Links to the raw reports.

### 4. Remove and check

1. Remove only approved groups. Right before deleting a duplicate, compare the hashes again and make sure the kept copy exists and is not empty. Delete a folder only if it still has 0 items, hidden ones included. Skip locked files (`-ErrorAction SilentlyContinue`).
2. Repeat the `dup` scan to show that the approved duplicates are gone. Do this before removing a downloaded scanner.
3. Check that kept copies, programs, marker files and game saves still exist.
4. If a group folder in `Downloads\Projects\` was removed, run `dyson sync --prune` and `dyson validate` (exit 0).
5. Remove the downloaded scanner and the reports, if approved.
