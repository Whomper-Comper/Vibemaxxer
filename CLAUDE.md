# Vibemaxxer — Claude Code project instructions

@AGENTS.md

## Claude Code notes

- Antigravity and Claude Code share this repo and the `main` branch. Edit shared content once (`Agent-Instructions/`, `actions/`, docs); only the Claude Code adapter lives in `claude/`.
- Deploy to Claude Code: `ant claude/scripts/sync-claude.mjs --dry-run`, then without `--dry-run`. See [claude/README.md](./claude/README.md).
- Where `AGENTS.md` or the rules mention Antigravity paths (`~/.gemini/...`), use the mapping in [claude/rules/CLAUDE-OVERLAY.md](./claude/rules/CLAUDE-OVERLAY.md).
- After editing `claude/` or `Agent-Instructions/hooks/`, run `ant claude/tests/claude_adapter_test.mjs`.
