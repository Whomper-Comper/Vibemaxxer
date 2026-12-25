# Vibemaxxer for Claude Code

This folder makes Vibemaxxer work with **Claude Code** as well as Antigravity. It is a thin adapter layer: rules, skills, hooks, actions and tools are not forked, so an update reaches Claude Code the next time you run the sync script.

## What maps to what

| Vibemaxxer | Claude Code | How |
| :--- | :--- | :--- |
| `Agent-Instructions/rules/AGENTS.md` (16 rules) | `~/.claude/CLAUDE.md` | Managed block that `@`-imports `~/.claude/vibemaxxer/AGENTS.md` + [`CLAUDE-OVERLAY.md`](./rules/CLAUDE-OVERLAY.md) (Antigravity → Claude Code mapping). Your own CLAUDE.md content is kept. |
| `Agent-Instructions/skills/*` (11 skills) | `~/.claude/skills/*` | Copied as-is (same `SKILL.md` format). |
| `actions/*.md` (4 playbooks) | `/vm-<action>` slash commands | `~/.claude/commands/vm-*.md`, each pointing at the playbook copy. |
| `hooks/safety-guard.mjs` (`PreToolUse`) | `PreToolUse` on `Bash\|PowerShell\|Write\|Edit\|MultiEdit\|NotebookEdit` | [`claude-hook-adapter.mjs`](./hooks/claude-hook-adapter.mjs) translates payloads and runs the **original** hook. `force_ask` → permission prompt, `deny` → blocked, `allow` → no opinion (Claude Code's own permissions still apply). |
| `hooks/long-work-ping.mjs` (`PreInvocation` + `Stop`) | `UserPromptSubmit` + `Stop` | Same adapter. |
| `scripts/finish-push.mjs` | `~/.claude/vibemaxxer/scripts/finish-push.mjs` | Copied. |
| Discord MCP (`mcp_config.json`) | User-scope MCP in `~/.claude.json` | See below. |
| Rust CLIs (`tesla`, `radiant`, `pharos`, `magnetar`, …) | Unchanged | Agent-agnostic; install with `scripts/install-tools.mjs`. |

## Install

From the repo root:

```powershell
ant .\claude\scripts\sync-claude.mjs --dry-run   # preview
ant .\claude\scripts\sync-claude.mjs             # deploy into %USERPROFILE%\.claude
```

Then start a new Claude Code session. Existing files are backed up to `~/.claude/vibemaxxer-backups/<timestamp>/`. Re-run after every `git pull`.

Options: `--no-backup`, `--claude-dir <dir>` (other config dir), `--runtime <path-to-ant.exe>` (defaults to `%USERPROFILE%\.ant\bin\ant.exe`, else `ant` on PATH), `--uninstall` (removes only what this script installed; your own hooks, settings and CLAUDE.md text stay).

### Discord MCP

With Claude Code closed, point the existing installer at Claude Code's user config:

```powershell
cd .\Discord-Antigravity-MCP\mcp
ant .\install.mjs --config "$env:USERPROFILE\.claude.json" --profile default --token <YOUR_PROFILE_MCP_TOKEN>
```

Check with `claude mcp list`. Rule 14 still applies: only use it in Discord sessions.

## Keeping both agents in sync

`Agent-Instructions/` and `actions/` are the single source for both agents. After changing them, deploy to each:

```powershell
ant .\Agent-Instructions\scripts\sync.mjs   # Antigravity (%USERPROFILE%\.gemini)
ant .\claude\scripts\sync-claude.mjs        # Claude Code (%USERPROFILE%\.claude)
```

## Test

```powershell
ant .\claude\tests\claude_adapter_test.mjs
```
