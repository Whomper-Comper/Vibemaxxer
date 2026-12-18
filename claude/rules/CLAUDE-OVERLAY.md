# Vibemaxxer on Claude Code (overlay)

The Vibemaxxer rules imported above were written for Google Antigravity. When running in **Claude Code**, read them with this mapping; everything else applies unchanged.

| Rules say | In Claude Code |
| :--- | :--- |
| Antigravity / the agent | Claude Code |
| `%USERPROFILE%\.gemini\AGENTS.md` | `~/.claude/CLAUDE.md` (managed Vibemaxxer block) + `~/.claude/vibemaxxer/AGENTS.md` |
| `%USERPROFILE%\.gemini\config\skills\` | `~/.claude/skills/` (same `SKILL.md` format, auto-discovered) |
| `%USERPROFILE%\.gemini\config\actions\<name>.md` | `~/.claude/vibemaxxer/actions/<name>.md`, also runnable as the `/vm-<name>` slash command |
| `%USERPROFILE%\.gemini\config\scripts\finish-push.mjs` | `~/.claude/vibemaxxer/scripts/finish-push.mjs` |
| `hooks.json` (`PreToolUse` / `PreInvocation` / `Stop`) | `~/.claude/settings.json` hooks (`PreToolUse` / `UserPromptSubmit` / `Stop`) via `claude-hook-adapter.mjs` |
| `mcp_config.json` | User-scope MCP in `~/.claude.json` (`claude mcp list`) |
| `/plan` | Plan mode (Shift+Tab) |
| `run_command` / `write_file` / `edit_file` | `Bash` (or `PowerShell`) / `Write` / `Edit` |
| A new Antigravity chat after syncing | A new Claude Code session (`/clear` or restart) |

- Re-deploy after pulling: `ant claude/scripts/sync-claude.mjs` (from the repo root). Do not edit `~/.claude/vibemaxxer/` by hand.
- `force_ask` from the safety guard shows up as a Claude Code permission prompt; `deny` blocks the tool call.
- Claude Code's own permission settings still apply on top of these rules; the guard never auto-approves anything.
