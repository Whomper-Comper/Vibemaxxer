# Agent-Instructions

Source of truth for every coding agent (Antigravity and Claude Code): universal rules (`AGENTS.md`), progressive-disclosure skills, zero-token lifecycle hooks, and the global `finish-push.mjs` workflow.

## Directory Layout

```text
Agent-Instructions/
├── README.md                        # This guide
├── AGENTS.md                        # Maintenance rules & verification checklist
├── rules/
│   └── AGENTS.md                    # 16 rules (~9.6 KB)
├── skills/                          # 11 skills: 10 stable + 1 WIP
│   ├── ant-js/                      # ANT JS/TS runtime CLI, APIs, Windows pitfalls
│   ├── bug-hunt/                    # Structured audit playbook for "optimize and bughunt"
│   ├── disk-cleanup/                # Routes Windows/dev/agent data cleanup (Magnetar) & duplicate audits
│   ├── docs-sync/                   # Pre-push README/AGENTS.md & finish-push.mjs workflow
│   ├── project-bootstrap/           # Clean new repo scaffold (ANT JS/TS or Python)
│   ├── project-library/             # Project library sync & workspace unification routing
│   ├── project-organizer/           # Routes single-project organization & clutter triage (Radiant)
│   ├── session-handoff/             # HANDOFF.md + safe cleanup + Delete-Request (Radiant trail)
│   ├── ssh-remote-ops/              # [WIP] Non-interactive SSH, SCP transfer & Linux server deploy
│   ├── universal-test/              # Multi-stack testing, hygiene & log compaction (Tesla)
│   └── windows-exe-release/         # Explicit EXE build & SHA-256 smoke-test checklist
├── hooks/                           # Shared hook scripts, plus Antigravity's hooks.json
│   ├── hooks.json                   # PreToolUse safety gate + PreInvocation/Stop ping config
│   ├── safety-guard.mjs             # Fast ANT command & file guard (0 prompt tokens)
│   └── long-work-ping.mjs           # Automatic Discord ping after long work (0 prompt tokens)
├── tests/
│   ├── hooks_test.mjs               # ANT test suite for safety & ping hooks
│   ├── guard_cases.mjs              # Guard decisions both agents must share
│   ├── sync_test.mjs                # sync.mjs, always in temporary home folders
│   ├── finish_push*_test.mjs        # finish-push.mjs in 3 independent files (isolated temp repos)
│   └── installer_test.mjs           # ANT test suite for ../scripts/install-tools.mjs
└── scripts/
    ├── finish-push.mjs              # Global GitHub finish-push + cleanup script
    ├── finish-push/                 # Its modules, installed next to it
    ├── sync.mjs                     # Installs everything for every agent
    ├── vibemaxxer.mjs               # `vibemaxxer status` and `vibemaxxer sync`
    └── sync.ps1                     # Forwards to sync.mjs
```

## Syncing Changes

Edit files inside `Agent-Instructions/` (never the installed copies), then run:

```powershell
ant .\scripts\sync.mjs --dry-run            # every agent found
ant .\scripts\sync.mjs
ant .\scripts\sync.mjs --agent claude       # or antigravity, or all
```

| Installed to | What |
| :--- | :--- |
| `~/.vibemaxxer/` | Hooks, scripts and playbooks, shared by every agent |
| `~/.gemini/` | Rules, skills and `hooks.json` for Antigravity, plus copies of the shared files at their older locations |
| `~/.claude/` | Rules, skills, `/vm-…` commands and hook settings for Claude Code |

Verify zero drift and per-turn token budget with `pharos sync-status --json` and `pharos tokens .`. Start a **new session** in each agent after syncing so the updated rules, skills, and hooks load cleanly.

## What This Setup Provides

- **Lean per-turn token footprint**: Global `rules/AGENTS.md` is kept under 10 KB and each user skill idle header is `< 200` B, loading bulky checklists and playbooks only on demand.
- **Hard safety gates (Rules 2, 3, 14 + `safety-guard.mjs`)**: Hard-denies agent edits to `access-policy.toml` or `discord-bot/.env`, and forces confirmation (`force_ask`) on `git push`, `finish-push push`, `install-tools --build`, destructive Git ops, and EXE builders.
- **Fast GitHub push & cleanup (`scripts/finish-push.mjs`)**: Runs secret/policy blocklist, personal-email guard (`--strict-email`), prebuilt `tesla` hygiene & optional `--test`, commits via stdin (PS 5.1 safe), pushes without `--force`, supports `--pr`, and audits surgical builds (preserving `target/release/*.exe`), untracked logs, and verified-pushed worktrees.
- **Long-work Discord pings (`long-work-ping.mjs`)**: Posts to your Discord webhook on `Stop` when a turn took longer than `VIBEMAXXER_PING_AFTER_SECS` (default `120`). Settings: [Discord pings](../README.md#discord-pings); nothing is sent without them.
- **Windows + ANT + Firefox + Pure-Black UI defaults (Rules 7, 12, 15, 16)**: `%USERPROFILE%\.ant\bin` on `PATH`, PowerShell 5.1 habits, Firefox default browser, square zero-glow black UI, and unified project library sync.

## Optional Token-Saving Tip for MCPs

Wrap project-specific MCP servers into local Antigravity plugins under `%USERPROFILE%\.gemini\config\plugins\<name>\` (`plugin.json` + `mcp_config.json`) so you can toggle them on/off cleanly per workflow.
