# Vibemaxxer on Claude Code

The rules above are shared by every coding agent. Only this differs here:

- **Plans**: `/plan` and `implementation_plan.md` mean plan mode (Shift+Tab).
- **Playbooks** are also `/vm-<name>` commands.
- **Shell**: follow the version your PowerShell tool states, not 5.1; the Bash tool takes Bash syntax. Commands you give the user should still work in 5.1.
- **Safety guard**: a flagged command becomes a permission prompt, an edit to a protected file is blocked. It never approves anything, so Claude Code's own permissions still apply.
- **MCP servers** at user level are in `~/.claude.json`.
- **Updating this setup**: run `vibemaxxer sync`, then start a new session. Never edit `~/.claude/vibemaxxer/` or `~/.vibemaxxer/` by hand.
