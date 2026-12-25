# Vibemaxxer on Claude Code

The rules above are shared by every coding agent. In Claude Code, only these points differ:

- **Plans**: `/plan` and `implementation_plan.md` mean plan mode (Shift+Tab).
- **Actions**: each playbook in `~/.vibemaxxer/actions/` is also a `/vm-<name>` command.
- **Shell**: follow the version your PowerShell tool states instead of assuming 5.1; the Bash tool takes Bash syntax. Commands you give the user to run should still work in 5.1.
- **Safety guard**: a flagged command becomes a permission prompt; edits to protected files are blocked. The guard never approves anything, so Claude Code's own permissions still apply.
- **MCP servers**: user-level servers are in `~/.claude.json`.
- **Updating this setup**: run `vibemaxxer sync`, then start a new session. Never edit `~/.claude/vibemaxxer/` or `~/.vibemaxxer/` by hand.
