# Action: Clean Up Computer, Caches & Agent Data

> **Summary:** Free disk space from build output, developer caches and old agent data, keeping release EXEs and chats

Prompts to copy are in [README.md](./README.md).

## Agent Playbook

Measure, show a plan, then delete only what the user approved. If they asked for one part (agent data, build output and caches, AI models), do only that part. The limits always apply.

### 1. Limits

Never delete:

- **Release programs**: `target\release\*.exe` and `*.dll`. Never run `cargo clean`. In a Rust `target\`, remove only `debug\` and, inside `release\`, `deps`, `build`, `incremental`, `.fingerprint`, `*.pdb`, `*.rlib` and `*.d`.
- **Antigravity** (`%USERPROFILE%\.gemini`): the active conversation (`antigravity\brain\<id>\`), every `.md` plan or walkthrough and every `.jsonl` transcript, `antigravity\conversations\`, `conversation_summaries.db`, `mcp\`, `bin\`, `config\` (skills, plugins, hooks, actions) and `AGENTS.md`.
- **Claude Code** (`%USERPROFILE%\.claude`): everything except old `vibemaxxer-backups\`. That includes `projects\` (transcripts and memory), `plans\`, `settings.json`, `CLAUDE.md`, `skills\`, `commands\` and `plugins\`, and also `%USERPROFILE%\.claude.json`.
- **T3 Code**: anything in `%USERPROFILE%\.t3`.
- **Projects**: `.git\`, source, `.env`, `access-policy.toml`, databases, datasets, settings.

Also:

- **Privacy**: stay in known cache, build and agent folders. Do not look through documents, photos or downloads.
- **Junctions**: skip every folder with the `ReparsePoint` attribute, both when measuring and when deleting (for example `AppData\Local\Application Data`, which has a translated name on other Windows languages, such as `Dados de Aplicativos`).
- **Leftovers inside projects** (`.superpowers\`, `baseline-tests.log`, `dist\stage-*`): propose them only if `git ls-files` shows that they are untracked.
- **Old worktrees** (`.gemini\antigravity\worktrees\`): propose removing one only if it has no uncommitted or untracked files **and** its `HEAD` exists in the parent repository. Otherwise never delete its source: offer only its `node_modules\` or `target\debug\`, and name the unmerged branch.

### 2. Measure (read-only)

1. Run `magnetar audit --scope all` in the `Vibecode-QOL` folder. It prints the free space and measures the rows marked M below, there and in the projects folder. It shows the first 15 finds; only `--json` lists all of them. In Antigravity, add `--active-conv <conversation id>`.
2. Measure the other rows with PowerShell. `Get-PSDrive -PSProvider FileSystem` shows the other drives, `pharos tokens .` the size of the Antigravity chats.

| What | Tier | Tell the user |
| :--- | :--- | :--- |
| M: Rust `target\debug\` and the intermediate files in `target\release\` | 1 | every `.exe` that stays |
| M: `.next\`, `.nuxt\`, `__pycache__\`, `dist\stage-*` and similar | 1 | rebuilt when needed |
| M: untracked `*.log` files in projects | 1 | which ones |
| M: pip, uv and npm caches, and `%LOCALAPPDATA%\CrashDumps` | 1 | packages are downloaded again when needed |
| `%LOCALAPPDATA%\Temp` | 1 | files in use are skipped |
| M: `%USERPROFILE%\.cargo\registry` | 2 | the next build downloads crates again |
| M: shader caches (`%LOCALAPPDATA%\NVIDIA\DXCache`, `D3DSCache`) | 2 | rebuilt; the next game start stutters briefly |
| M: Antigravity media: `brain\*\.tempmediaStorage\`, pictures and videos in `brain\*`, `browser_recordings\`; and scratch: `brain\*\scratch\`, `antigravity\scratch\` | 2 | old chats lose pictures and videos; text, plans and transcripts stay (show how small the `.md` files are) |
| Backups made by `vibemaxxer sync`: `.claude\vibemaxxer-backups\`, `.vibemaxxer\backups\`, `.gemini\.backups\` (M) | 2 | keep the newest |
| Recycle Bin (count and size: `Shell.Application`, namespace 10) | 2 | gone for good |
| `%LOCALAPPDATA%\pnpm`, `%LOCALAPPDATA%\Yarn` | 2 | `pnpm store prune` removes only packages nothing uses |
| Old installer files (`NVIDIA Corporation\GeforceNowInstallerFiles`, `*_tempNew`) | 2 | last change |
| Toolchains copied into projects (`.tools\`), replaced programs (`*.prev*.exe`) | 2 | that the installed toolchain or the current `.exe` covers them |
| Old profile folders in `.gemini\` (`antigravity-backup`, `antigravity-ide`, `antigravity-browser-profile`) | 2 | last change; gone for good |
| Untracked leftovers and old worktrees | 2 | the results of the Git checks above |
| Only if asked: AI models (`%USERPROFILE%\.cache\whisper`, `huggingface`, `torch`, Ollama) and GPU Python packages (`torch`, `torchaudio`, `transformers`, `openai-whisper`, `faster-whisper`) | 2 | needed again for local use; which datasets, databases, `.venv`s and MCP servers stay |
| Large personal folders, games, archives, `.git\` histories, `.claude\projects\`, `C:\Windows\SoftwareDistribution\Download\` | 3 | size only; Windows Disk Cleanup handles Windows' own files |

Warn the user against deleting duplicates across the whole drive with another program: on a developer's computer most matches are Rust crates, `node_modules` and Python files that projects need.

### 3. Plan, then wait for approval

Show exact sizes by tier (Antigravity: a plan with `RequestFeedback: true`; Claude Code: plan mode).

- **Tier 1**: safe, selected by default.
- **Tier 2**: each item is a separate choice, with its trade-off.
- **Tier 3**: for information, never touched.

### 4. Clean up

1. Delete Tier 1 and the approved Tier 2 items, nothing else. Preview, then run without `--dry-run`:
   ```powershell
   magnetar clean --scope all --tier1 --dry-run
   ```
   `--tier1` means `--builds --logs --caches`. Add what was approved: `--gemini-media`, `--gemini-scratch`, `--gemini-backups` (removes all of `.gemini\.backups\`), `--cargo-cache`, `--shader-cache`; and `--active-conv` as before.
2. In `Temp`, delete the top-level items with `-ErrorAction SilentlyContinue`, and report how many were deleted and skipped.
3. Use the tools' own commands: `pnpm.cmd store prune`, `Clear-RecycleBin -Force` (only if approved), `git worktree remove <path>` (never `--force`) and then `git worktree prune`.
4. Uninstall only the approved Python packages.
5. If the user also wants to find duplicates, empty folders or old `.bak` files, continue with `duplicate-and-tidiness-audit.md`.

### 5. Check and report

1. Free space before and after, and the gain.
2. Every release `.exe` from the plan exists and is larger than 0 bytes.
3. In `.gemini`: `config\`, `AGENTS.md`, `antigravity\conversations\`, `conversation_summaries.db` and the active conversation are intact. Report the new size.
4. `dyson validate` exits 0, and `git status -s` in the cleaned projects shows no change to tracked files.
5. After uninstalling packages: the remaining `.venv`s (MCP servers, local web apps) still import what they need.
