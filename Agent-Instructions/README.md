# Agent-Instructions

Source-of-truth directory for global Antigravity customizations: universal rules (`AGENTS.md`), progressive-disclosure skills, and zero-token lifecycle hooks.

## Directory Layout

```text
Agent-Instructions/
├── README.md                        # This guide
├── AGENTS.md                        # Repo-specific maintenance rules
├── rules/
│   └── AGENTS.md                    # Source for %USERPROFILE%\.gemini\AGENTS.md (16 rules)
├── skills/                          # Source for %USERPROFILE%\.gemini\config\skills\ (10 skills)
│   ├── ant-js/                      # ANT JS/TS runtime CLI, APIs, Windows gotchas
│   ├── antigravity-library/         # Project library sync & full workspace unification routing
│   ├── bug-hunt/                    # Structured audit playbook for "optimize and bughunt"
│   ├── disk-cleanup/                # Routes Windows/dev/Antigravity cleanup & duplicate audits
│   ├── docs-sync/                   # Pre-push README/AGENTS.md & post-push worktree checklist
│   ├── project-bootstrap/           # Clean new repo scaffold (ANT JS/TS or Python)
│   ├── project-organizer/           # Routes single-project organization & clutter triage
│   ├── session-handoff/             # HANDOFF.md + safe cleanup + Delete-Request workflow
│   ├── universal-test/              # Token-efficient multi-stack testing & hygiene (vibetest)
│   └── windows-exe-release/         # Explicit EXE build & smoke-test checklist
├── hooks/                           # Source for %USERPROFILE%\.gemini\config\hooks.json & hooks/
│   ├── hooks.json                   # PreToolUse safety gate + PreInvocation/Stop ping config
│   ├── safety-guard.mjs             # Fast ANT command & file guard (0 prompt tokens)
│   └── long-work-ping.mjs           # Automatic Discord ping after long work (0 prompt tokens)
├── tests/
│   ├── hooks_test.mjs               # Automated ANT test suite for safety & ping hooks
│   ├── finish_push_test.mjs         # Automated ANT test suite for finish-push.mjs (isolated temp repos)
│   └── installer_test.mjs           # Automated ANT test suite for ../scripts/install-tools.mjs
└── scripts/
    ├── finish-push.mjs              # Global GitHub finish-push + cleanup script (synced to config/scripts/)
    ├── sync.mjs                     # Primary ANT sync script (also syncs ../actions/ & finish-push.mjs)
    └── sync.ps1                     # PowerShell equivalent (run with -ExecutionPolicy Bypass)
```

## Syncing Changes to Antigravity

Edit files inside `Agent-Instructions/` (never edit copies under `%USERPROFILE%\.gemini\` directly, or they will drift), then run:

```powershell
# Recommended (fast, uses ANT, no PowerShell ExecutionPolicy prompt):
ant .\scripts\sync.mjs --dry-run
ant .\scripts\sync.mjs

# PowerShell alternative:
powershell -ExecutionPolicy Bypass -File .\scripts\sync.ps1 -DryRun
powershell -ExecutionPolicy Bypass -File .\scripts\sync.ps1
```

Open a **new Antigravity chat** after syncing so the updated global rules, skills, and hooks load cleanly.

## What This Setup Provides

- **Token-saving chat replies (Rule 6)**: Agents default to short, plain language without unsolicited internal walkthroughs, while keeping implementation plans, docs, handoffs, and `Delete-Request` explanations detailed.
- **Hard safety gates (Rules 2, 3, 14 + `safety-guard.mjs`)**:
  - Runs via `%USERPROFILE%\.ant\bin\ant.exe` (~20ms overhead, 0 prompt tokens) on `run_command`, `write_file`, and `edit_file`.
  - **Hard-denies** agent edits to `access-policy.toml` or `discord-bot/.env`.
  - Forces confirmation (`force_ask`) on `git push`, `finish-push.mjs push` / `finish-push push` (non-dry-run), `install-tools.mjs --build`, destructive Git operations (`reset --hard`, `clean -f`, `worktree remove --force`), and EXE/installer build tools (`ant compile`, `pyinstaller`, `nuitka`, `electron-builder`, `iscc`, `makensis`, `tauri build`).
- **Fast GitHub push & cleanup workflow (`scripts/finish-push.mjs`, synced to `config/scripts/`)**: Runs secret/policy blocklist, personal-email guard (`--strict-email`), prebuilt `vibetest` hygiene & optional `--test`, stages, commits with the agent-written title/bullets, pushes without `--force`, supports optional `--pr` on feature branches, and audits surgical build artifacts (preserving `target/release/*.exe`), untracked logs, and verified-pushed worktrees. Finishing a plan always ends with a clear closing prompt; replying **`"work is finished"`** builds the final `.exe` (if applicable), runs `finish-push.mjs push --clean-builds`, and still asks before clearing logs/worktrees.
- **Automatic long-work Discord pings (`long-work-ping.mjs`)**: Tracks turn start on `PreInvocation` and notifies the local Discord bridge on `Stop` if elapsed time exceeds the configured threshold (default `120s`), failing silently if the bot is offline.
- **Progressive-disclosure skills & `actions/`**: Full ANT docs, library conventions, and workflow playbooks live in `skills/` and top-level [`../actions/`](../actions/) (synced per entry to `%USERPROFILE%\.gemini\config\actions\`, preserving custom user action files), costing only ~30 tokens idle per skill and loading only when triggered.
- **Session handoff + `Delete-Request` (Rule 8)**: Asking for a handoff creates `HANDOFF.md`, removes only 100% disposable temp files, and outputs an explained `Delete-Request` list for anything uncertain before touching it.
- **Windows + ANT + Firefox + Black UI defaults (Rules 7, 12, 15, 16)**: `%USERPROFILE%\.ant\bin` on User `PATH`, PowerShell 5.1 habits, Firefox (`C:\Program Files\Mozilla Firefox\firefox.exe`), sleek square pure-black zero-glow UI default, and unified Antigravity project library sync.

## Optional Token-Saving Tip for MCPs

If you have project-specific MCP servers in `%USERPROFILE%\.gemini\config\mcp_config.json` that you don't use in every session, wrap each one into a local Antigravity plugin under `%USERPROFILE%\.gemini\config\plugins\<name>\` (`plugin.json` + `mcp_config.json`) so you can toggle them on/off cleanly per workflow.
