# Vibemaxxer for Claude Code

Claude Code and Antigravity share rules, skills, hooks, playbooks, commands and the projects folder. This folder holds only what Claude Code needs on top: a hook adapter, a short list of differences, and their tests.

## What goes where

| Vibemaxxer | Claude Code | How |
| :--- | :--- | :--- |
| `Agent-Instructions/rules/AGENTS.md` | `~/.claude/CLAUDE.md` | A marked block imports `~/.claude/vibemaxxer/AGENTS.md` and [`CLAUDE-OVERLAY.md`](./rules/CLAUDE-OVERLAY.md). Your own text stays. |
| `Agent-Instructions/skills/*` | `~/.claude/skills/*` | The same `SKILL.md` files. |
| `actions/*.md` | `/vm-<name>` commands | `~/.claude/commands/vm-*.md`, each pointing to the playbook in `~/.vibemaxxer/actions/`. |
| `hooks/safety-guard.mjs` | `PreToolUse` hook for the shells, Monitor, file editing and T3 Code's pull request tools | The [adapter](./hooks/claude-hook-adapter.mjs) calls the shared guard. A flagged command becomes a permission prompt, an edit to a protected file is blocked, and Claude Code's own permissions decide the rest. If the guard cannot load, it asks. |
| `hooks/user-approval.mjs` | `UserPromptSubmit` hook | Notes "push approved" or "pull request approved" in the temp folder until the turn ends, never your message. The guard then does not ask again. |
| `hooks/long-work-ping.mjs` | `UserPromptSubmit` and `Stop` hooks | Sends the [Discord ping](../README.md#discord-pings) when a long turn ends. |
| No credit lines in commits and pull requests | `attribution` in `~/.claude/settings.json` | Turned off, unless you set it yourself. |

The commands (`tesla`, `radiant`, `dyson` and the others) are the same for every agent.

## Install

From the root of the repository:

```powershell
ant .\Agent-Instructions\scripts\sync.mjs --dry-run   # preview, for every agent found
ant .\Agent-Instructions\scripts\sync.mjs             # install
```

Then start a new Claude Code session. Repeat it after every `git pull`, or run `vibemaxxer sync` from any folder. Changed files are first copied to `~/.claude/vibemaxxer-backups/<timestamp>/`.

- `--agent claude` leaves Antigravity alone (`claude\scripts\sync-claude.mjs` is a shortcut for it). With `--uninstall`, it removes what was installed for Claude Code and keeps your own hooks, settings and CLAUDE.md text; the shared files in `~/.vibemaxxer` stay.
- `--claude-dir <dir>` uses another settings folder, `--runtime <path-to-ant.exe>` another ANT (default: `%USERPROFILE%\.ant\bin\ant.exe`, otherwise `ant` on `PATH`). `--no-backup` and `--json` do what they say.

`vibemaxxer status` or `pharos sync-status --agent claude` checks the result.

## Test

```powershell
ant .\claude\tests\claude_adapter_test.mjs
ant .\Agent-Instructions\tests\sync_test.mjs
```
