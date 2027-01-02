# Agent-Instructions

Rules, skills, hooks and scripts that every coding agent (Antigravity and Claude Code) shares. Edit them here, never the installed copies.

```text
Agent-Instructions/
├── AGENTS.md                    # How to maintain this folder
├── rules/AGENTS.md              # Rules that every agent loads into each conversation
├── skills/                      # Instructions that load only when a task needs them
├── hooks/                       # Scripts that run beside the agent and use none of its tokens
│   ├── safety-guard.mjs         # Asks before pushes, destructive Git commands and EXE builds
│   ├── user-approval.mjs        # Notices when the user just asked for a push or a pull request
│   ├── long-work-ping.mjs       # Discord message when a long task ends
│   └── hooks.json               # Hook settings for Antigravity
├── scripts/
│   ├── sync.mjs                 # Installs all of this for every agent (sync.ps1 forwards to it)
│   ├── vibemaxxer.mjs           # The `vibemaxxer` command: status, sync, ping
│   ├── finish-push.mjs          # Push, GitHub Actions and cleanup; its code is in finish-push/
│   └── chompzilla.mjs           # Servers and databases; its code is in chompzilla/
└── tests/                       # Plain ANT scripts, run with `tesla run . --only ant`
```

What each part does: [rules](../website/content/agent/rules.md), [skills](../website/content/agent/skills.md), [safety guard and pings](../website/content/agent/hooks.md), [finish-push](../website/content/agent/finish-push.md), [Chompzilla](../website/content/cli/chompzilla.md).

## Install your changes

```powershell
ant .\scripts\sync.mjs --dry-run         # preview, for every agent found
ant .\scripts\sync.mjs                   # install
ant .\scripts\sync.mjs --agent claude    # or antigravity, or all
```

| Folder | What goes there |
| :--- | :--- |
| `~/.vibemaxxer/` | Hooks, scripts and playbooks, shared by every agent |
| `~/.gemini/` | Rules, skills and `hooks.json` for Antigravity, and copies of the shared files at their older locations |
| `~/.claude/` | Rules, skills, `/vm-…` commands and settings for Claude Code ([details](../claude/README.md)) |
| `~/.t3/userdata/providers/antigravity/<id>/` | Safety guard and pings for Antigravity inside T3 Code |

Then start a new session in each agent. `pharos sync-status` checks the installed copies, and `pharos tokens .` shows what each agent loads into every conversation. Keep that small: the rules below 10 KB, each skill description below 260 B, everything else in files that load on demand.

## Tip: switch MCP servers off in Antigravity

Put the MCP servers of one project into a plugin, `%USERPROFILE%\.gemini\config\plugins\<name>\` with `plugin.json` and `mcp_config.json`. You can then turn them off when you do not need them, which saves tokens.
