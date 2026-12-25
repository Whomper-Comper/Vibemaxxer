# Vibemaxxer for Claude Code

Claude Code and Antigravity use the same rules, skills, hooks, playbooks, tools and projects folder. This folder holds only what Claude Code needs on top: a hook adapter, a short list of differences, and their tests.

## What goes where

| Vibemaxxer | Claude Code | How |
| :--- | :--- | :--- |
| `Agent-Instructions/rules/AGENTS.md` (16 rules) | `~/.claude/CLAUDE.md` | A managed block imports `~/.claude/vibemaxxer/AGENTS.md` and [`CLAUDE-OVERLAY.md`](./rules/CLAUDE-OVERLAY.md). Your own text in CLAUDE.md is kept. |
| `Agent-Instructions/skills/*` (11 skills) | `~/.claude/skills/*` | Same `SKILL.md` files. |
| `actions/*.md` (4 playbooks) | `/vm-<action>` commands | `~/.claude/commands/vm-*.md`, each pointing at the shared playbook in `~/.vibemaxxer/actions/`. |
| `hooks/safety-guard.mjs` | `PreToolUse` on shell and file-editing tools | [`claude-hook-adapter.mjs`](./hooks/claude-hook-adapter.mjs) calls the shared guard. A flagged command becomes a permission prompt and a protected file is blocked; otherwise Claude Code's own permissions decide. If the guard cannot load, it asks. |
| `hooks/long-work-ping.mjs` | `UserPromptSubmit` + `Stop` | Same adapter. |
| `scripts/finish-push.mjs`, `scripts/vibemaxxer.mjs` | `~/.vibemaxxer/scripts/` | Shared by all agents. |
| Discord MCP | User-level MCP in `~/.claude.json` | See below. |
| Rust CLIs (`tesla`, `radiant`, `pharos`, `magnetar`, …) | Unchanged | Install with `scripts/install-tools.mjs`. |

## Install

From the repo root:

```powershell
ant .\Agent-Instructions\scripts\sync.mjs --dry-run   # preview, every agent found
ant .\Agent-Instructions\scripts\sync.mjs             # install
```

Add `--agent claude` to leave Antigravity alone (`claude\scripts\sync-claude.mjs` is a shortcut for that). Then start a new Claude Code session. Changed files are backed up to `~/.claude/vibemaxxer-backups/<timestamp>/` first. Run it again after every `git pull`, or use `vibemaxxer sync` from any folder.

Options: `--no-backup`, `--json`, `--claude-dir <dir>` (other config folder), `--runtime <path-to-ant.exe>` (default `%USERPROFILE%\.ant\bin\ant.exe`, else `ant` on PATH). `--agent claude --uninstall` removes what was installed for Claude Code and keeps your own hooks, settings and CLAUDE.md text; the shared files in `~/.vibemaxxer` stay for other agents.

Check the result with `vibemaxxer status` or `pharos sync-status --agent claude`.

### Discord MCP

With Claude Code closed, point the existing installer at Claude Code's user config:

```powershell
cd .\Discord-Antigravity-MCP\mcp
ant .\install.mjs --config "$env:USERPROFILE\.claude.json" --profile default --token <YOUR_PROFILE_MCP_TOKEN>
```

Check with `claude mcp list`. Rule 14 still applies: only use it in Discord sessions.

## Test

```powershell
ant .\claude\tests\claude_adapter_test.mjs
ant .\Agent-Instructions\tests\sync_test.mjs
```
