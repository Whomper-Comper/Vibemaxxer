# Vibemaxxer — Workspace Agent Instructions

This monorepo (`Vibemaxxer`, locally `Vibecode-QOL`) contains four maintained components:

1. **[`Agent-Instructions/`](./Agent-Instructions/)** — Global Antigravity rules (`rules/AGENTS.md`), 7 progressive-disclosure skills (`skills/`), zero-token hooks (`hooks/`), and sync scripts (`scripts/sync.mjs`, `scripts/sync.ps1`). See [Agent-Instructions/AGENTS.md](./Agent-Instructions/AGENTS.md).
2. **[`Discord-Antigravity-MCP/`](./Discord-Antigravity-MCP/)** — Rust Discord bot + SQLite + GitHub watcher + embedded Web UI/Activity (`discord-bot/`), ANT TypeScript MCP server + installer (`mcp/`), and Windows startup launchers. See [Discord-Antigravity-MCP/AGENTS.md](./Discord-Antigravity-MCP/AGENTS.md).
3. **[`utils/antigravity-launcher/`](./utils/antigravity-launcher/)** — Pure-Rust native `egui` project launcher GUI (`antigravity-library`, unified `LIBRARY | BOT PANEL` by default or standalone via `--no-default-features`) and library sync CLI (`antigravity-sync`). See [utils/antigravity-launcher/AGENTS.md](./utils/antigravity-launcher/AGENTS.md).
4. **[`utils/local-bot-control-panel/`](./utils/local-bot-control-panel/)** — Pure-Rust dual-mode Windows Local + Oracle Cloud VM (SSH/PM2) Discord Bot Control Panel (`local-bot-panel` standalone binary + embeddable `local_bot_control_panel` library). See [utils/local-bot-control-panel/AGENTS.md](./utils/local-bot-control-panel/AGENTS.md).

## Key Rules Across the Monorepo

- **No personal info in tracked files**: Never commit personal Windows usernames, real emails, Discord user IDs, private tokens, `.env`, or live `access-policy.toml` files. Always use `%USERPROFILE%`, `~`, `os.homedir()`, or generic placeholders (`default`, `YOUR_USER`, `testuser`).
- **Immutable local policy & secrets**: Never edit `Discord-Antigravity-MCP/discord-bot/access-policy.toml` or `.env` (enforced by `safety-guard.mjs`). Only edit `*.example.*` templates.
- **Sync after global customization edits**: After editing anything in `Agent-Instructions/`, run `ant .\Agent-Instructions\scripts\sync.mjs` to deploy to `%USERPROFILE%\.gemini\`.
- **Verification commands** (observe global Rule 3 for EXE builds):
  - `Agent-Instructions`: `ant .\Agent-Instructions\scripts\sync.mjs --dry-run` (and keep `rules/AGENTS.md` under `24,000` bytes).
  - `Discord-Antigravity-MCP/mcp`: `ant .\Discord-Antigravity-MCP\mcp\test\mcp_test.mjs`
  - `Discord-Antigravity-MCP/discord-bot`: `cargo check` (or `cargo test` when authorized)
  - `utils/antigravity-launcher`: `cargo check`, `cargo check --no-default-features` (or `cargo test` when authorized)
  - `utils/local-bot-control-panel`: `cargo check --all-targets` (or `cargo test` when authorized)
- **Git hygiene**: Never push to GitHub unless explicitly requested. Keep commit author metadata free of personal emails (`git config user.email "Whomper-Comper@users.noreply.github.com"`).
