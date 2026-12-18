# Vibemaxxer — Claude Code project instructions

@AGENTS.md

## Claude Code notes (`claude` branch)

- This branch is `main` + a Claude Code adapter layer. It is kept in sync with `main` automatically by `.github/workflows/claude-autosync.yml`. **Make toolkit changes on `main`**; only Claude-specific files live here: `CLAUDE.md`, `claude/`, `.github/workflows/claude-autosync.yml`.
- Do not edit shared files (`Agent-Instructions/`, `actions/`, `utils/`, docs) on this branch: it creates merge conflicts for the autosync.
- Deploy to Claude Code: `ant claude/scripts/sync-claude.mjs --dry-run`, then without `--dry-run`. See [claude/README.md](./claude/README.md).
- Where `AGENTS.md` or the rules mention Antigravity paths (`~/.gemini/...`), use the mapping in [claude/rules/CLAUDE-OVERLAY.md](./claude/rules/CLAUDE-OVERLAY.md).
- After editing anything in `claude/`, run `ant claude/tests/claude_adapter_test.mjs`.
