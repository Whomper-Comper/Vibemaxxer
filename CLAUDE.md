# Vibemaxxer — Claude Code project instructions

@AGENTS.md

## Claude Code notes

- Antigravity and Claude Code share this repo and the `main` branch. Edit shared content once (`Agent-Instructions/`, `actions/`, docs); only the Claude Code adapter lives in `claude/`.
- Install for both agents: `ant Agent-Instructions/scripts/sync.mjs --dry-run`, then without `--dry-run`. See [claude/README.md](./claude/README.md).
- The few differences between the agents are listed in [claude/rules/CLAUDE-OVERLAY.md](./claude/rules/CLAUDE-OVERLAY.md).
- After editing `claude/` or `Agent-Instructions/hooks/`, run `ant claude/tests/claude_adapter_test.mjs` and `ant Agent-Instructions/tests/hooks_test.mjs`.
