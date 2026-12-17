# Agent-Instructions

Source-of-truth directory for global Antigravity customizations: universal rules (`AGENTS.md`), progressive-disclosure skills, zero-token lifecycle hooks, and the global `finish-push.mjs` workflow.

## Directory Layout

```text
Agent-Instructions/
├── README.md                        # This guide
├── AGENTS.md                        # Maintenance rules & verification checklist
├── rules/
│   └── AGENTS.md                    # Source for %USERPROFILE%\.gemini\AGENTS.md (16 rules, ~8.5 KB)
├── skills/                          # Source for %USERPROFILE%\.gemini\config\skills\ (11 skills: 10 stable + 1 WIP)
│   ├── ant-js/                      # ANT JS/TS runtime CLI, APIs, Windows pitfalls
│   ├── antigravity-library/         # Project library sync & workspace unification routing
│   ├── bug-hunt/                    # Structured audit playbook for "optimize and bughunt"
│   ├── disk-cleanup/                # Routes Windows/dev/Antigravity cleanup (Magnetar) & duplicate audits
│   ├── docs-sync/                   # Pre-push README/AGENTS.md & finish-push.mjs workflow
│   ├── project-bootstrap/           # Clean new repo scaffold (ANT JS/TS or Python)
│   ├── project-organizer/           # Routes single-project organization & clutter triage (Radiant)
│   ├── session-handoff/             # HANDOFF.md + safe cleanup + Delete-Request (Radiant trail)
│   ├── ssh-remote-ops/              # [WIP] Non-interactive SSH, SCP transfer & Linux server deploy
│   ├── universal-test/              # Multi-stack testing, hygiene & log compaction (Tesla)
│   └── windows-exe-release/         # Explicit EXE build & SHA-256 smoke-test checklist
├── hooks/                           # Source for %USERPROFILE%\.gemini\config\hooks.json & hooks/
│   ├── hooks.json                   # PreToolUse safety gate + PreInvocation/Stop ping config
│   ├── safety-guard.mjs             # Fast ANT command & file guard (0 prompt tokens)
│   └── long-work-ping.mjs           # Automatic Discord ping after long work (0 prompt tokens)
├── tests/
│   ├── hooks_test.mjs               # ANT test suite for safety & ping hooks
│   ├── finish_push_test.mjs         # ANT test suite for finish-push.mjs (isolated temp repos)
│   └── installer_test.mjs           # ANT test suite for ../scripts/install-tools.mjs
└── scripts/
    ├── finish-push.mjs              # Global GitHub finish-push + cleanup script (synced to config/scripts/)
    ├── sync.mjs                     # Primary ANT sync script (also syncs ../actions/ & finish-push.mjs)
    └── sync.ps1                     # PowerShell equivalent (run with -ExecutionPolicy Bypass)
```

## Syncing Changes to Antigravity

Edit files inside `Agent-Instructions/` (never edit `%USERPROFILE%\.gemini\` directly), then run:

```powershell
# Recommended (fast, uses ANT):
ant .\scripts\sync.mjs --dry-run
ant .\scripts\sync.mjs

# PowerShell alternative:
powershell -ExecutionPolicy Bypass -File .\scripts\sync.ps1 -DryRun
powershell -ExecutionPolicy Bypass -File .\scripts\sync.ps1
```

Verify zero drift and per-turn token budget with `pharos sync-status --json` and `pharos tokens .`. Open a **new Antigravity chat** after syncing so the updated rules, skills, and hooks load cleanly.

## What This Setup Provides

- **Lean per-turn token footprint**: Global `rules/AGENTS.md` is kept ~8.5 KB and each user skill idle header is `< 200` B, loading bulky checklists and playbooks only on demand.
- **Hard safety gates (Rules 2, 3, 14 + `safety-guard.mjs`)**: Hard-denies agent edits to `access-policy.toml` or `discord-bot/.env`, and forces confirmation (`force_ask`) on `git push`, `finish-push push`, `install-tools --build`, destructive Git ops, and EXE builders.
- **Fast GitHub push & cleanup (`scripts/finish-push.mjs`)**: Runs secret/policy blocklist, personal-email guard (`--strict-email`), prebuilt `tesla` hygiene & optional `--test`, commits via stdin (PS 5.1 safe), pushes without `--force`, supports `--pr`, and audits surgical builds (preserving `target/release/*.exe`), untracked logs, and verified-pushed worktrees.
- **Long-work Discord pings (`long-work-ping.mjs`)**: Notifies the local Discord bridge on `Stop` when elapsed turn time exceeds the threshold (default `120s`), failing silently if offline.
- **Windows + ANT + Firefox + Pure-Black UI defaults (Rules 7, 12, 15, 16)**: `%USERPROFILE%\.ant\bin` on `PATH`, PowerShell 5.1 habits, Firefox default browser, square zero-glow black UI, and unified project library sync.

## Optional Token-Saving Tip for MCPs

Wrap project-specific MCP servers into local Antigravity plugins under `%USERPROFILE%\.gemini\config\plugins\<name>\` (`plugin.json` + `mcp_config.json`) so you can toggle them on/off cleanly per workflow.
