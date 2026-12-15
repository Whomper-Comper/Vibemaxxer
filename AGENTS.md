# Vibemaxxer — Workspace Agent Instructions

This monorepo (`Vibemaxxer`, locally `Vibecode-QOL`) contains **sixteen maintained components**. **Changing or extending the toolkit?** Read **[`docs/TOOLKIT-GUIDE.md`](./docs/TOOLKIT-GUIDE.md)** first for architecture rules, cross-component checklists, and verified ANT/Windows pitfalls.

1. **[`Agent-Instructions/`](./Agent-Instructions/)** — Global Antigravity rules (`rules/AGENTS.md`), 10 progressive-disclosure skills (`skills/`), zero-token hooks (`hooks/`), global GitHub push/cleanup workflow script (`scripts/finish-push.mjs`), ANT test suites (`tests/hooks_test.mjs`, `tests/finish_push_test.mjs`, `tests/installer_test.mjs`), and sync scripts (`scripts/sync.mjs`, `scripts/sync.ps1`). See [Agent-Instructions/AGENTS.md](./Agent-Instructions/AGENTS.md).
2. **[`actions/`](./actions/)** — Self-contained copy-paste prompts and plan-first agent playbooks (workspace unification, single-project organization, Windows/Antigravity cleanup, read-only duplicate/tidiness audit), synced to `%USERPROFILE%\.gemini\config\actions\`. See [actions/README.md](./actions/README.md).
3. **[`scripts/install-tools.mjs`](./scripts/install-tools.mjs)** — **Installer**: ANT script deploying compiled Vibemaxxer CLIs + `finish-push.cmd` shim into `%USERPROFILE%\.vibemaxxer\bin\` and managing Windows User `PATH` (`status`, `install`, `uninstall`).
4. **[`Discord-Antigravity-MCP/`](./Discord-Antigravity-MCP/)** — Rust Discord bot + SQLite + GitHub watcher + embedded Web UI/Activity (`discord-bot/`), ANT TypeScript MCP server + installer (`mcp/`), and Windows startup launchers. See [Discord-Antigravity-MCP/AGENTS.md](./Discord-Antigravity-MCP/AGENTS.md).
5. **[`utils/antigravity-launcher/`](./utils/antigravity-launcher/)** — Pure-Rust native `egui` project launcher GUI (`antigravity-library`, unified `LIBRARY | BOT PANEL` by default or standalone via `--no-default-features`) and library sync CLI (`antigravity-sync`). See [utils/antigravity-launcher/AGENTS.md](./utils/antigravity-launcher/AGENTS.md).
6. **[`utils/czkawka-lite/`](./utils/czkawka-lite/)** — Cut-down pure-Rust duplicate file checker (MIT-adapted Czkawka BLAKE3/prehash/hardlink engine, Rule 15 pure-black `egui` GUI `czkawka-lite`, and read-only CLI `czkawka-lite-cli`). See [utils/czkawka-lite/AGENTS.md](./utils/czkawka-lite/AGENTS.md).
7. **[`utils/local-bot-control-panel/`](./utils/local-bot-control-panel/)** — Pure-Rust dual-mode Windows Local + Oracle Cloud VM (SSH/PM2) Discord Bot Control Panel (`local-bot-panel` standalone binary + embeddable `local_bot_control_panel` library). See [utils/local-bot-control-panel/AGENTS.md](./utils/local-bot-control-panel/AGENTS.md).
8. **[`utils/vibetest/`](./utils/vibetest/)** — Universal, token-efficient multi-stack test runner and static code-hygiene CLI (`vibetest`) with Windows Job Object timeouts and Rule 3 EXE-build guards. See [utils/vibetest/AGENTS.md](./utils/vibetest/AGENTS.md).
9. **[`utils/parm/`](./utils/parm/)** — **PARM** (*Planned for Agents Repo Mapper*): budget-capped `.gitignore`-aware repo tree, public symbol outline, and Git diff summary CLI (`parm`). See [utils/parm/AGENTS.md](./utils/parm/AGENTS.md).
10. **[`utils/et/`](./utils/et/)** — **ET** (*Env Tools*): secret-safe `.env` key diff, BLAKE3 `~/.gemini` sync-drift checker, and toolchain/MCP/`.venv` doctor CLI (`et`). See [utils/et/AGENTS.md](./utils/et/AGENTS.md).
11. **[`utils/a-sock/`](./utils/a-sock/)** — **A SOCK** (*Agentic Speedy cOdebase Cleaner Kit*): parallel, junction-safe surgical build, dev cache, and `~/.gemini` cleaner CLI (`a-sock`). See [utils/a-sock/AGENTS.md](./utils/a-sock/AGENTS.md).
12. **[`utils/pwp/`](./utils/pwp/)** — **PwP** (*Ports & Processes Watcher*): native Win32 listening-port watcher, `library.json` matcher, and safe process-tree killer CLI (`pwp`). See [utils/pwp/AGENTS.md](./utils/pwp/AGENTS.md).
13. **[`utils/dung-beetle/`](./utils/dung-beetle/)** — **Dung Beetle**: rolls messy compiler/test/runtime logs into compact, ANSI-free, deduplicated error blocks under a line budget (`dung-beetle`). See [utils/dung-beetle/AGENTS.md](./utils/dung-beetle/AGENTS.md).
14. **[`utils/pheromones/`](./utils/pheromones/)** — **Pheromones**: Rule 8 agent trail & `HANDOFF.md` generator combining Git diff `TODO`s, active `pwp` ports, and Tier A/B `Delete-Request` triage (`pheromones`). See [utils/pheromones/AGENTS.md](./utils/pheromones/AGENTS.md).
15. **[`utils/meerkat/`](./utils/meerkat/)** — **Meerkat**: parallel multi-repo watch flagging unpushed commits, dirty trees, stashes, and worktrees across all local projects (`meerkat`). See [utils/meerkat/AGENTS.md](./utils/meerkat/AGENTS.md).
16. **[`utils/whtmt/`](./utils/whtmt/)** — **WHTMT?** (*What Happened To My Tokens?*): measures per-turn fixed overhead (`AGENTS.md`, idle skill headers, MCP schemas) and `~/.gemini/antigravity/brain/` usage (`whtmt`). See [utils/whtmt/AGENTS.md](./utils/whtmt/AGENTS.md).

## Key Rules Across the Monorepo

- **No personal info in tracked files**: Never commit personal Windows usernames, real emails, Discord user IDs, private tokens, `.env`, or live `access-policy.toml` files. Always use `%USERPROFILE%`, `~`, `os.homedir()`, or generic placeholders (`default`, `YOUR_USER`, `testuser`).
- **Immutable local policy & secrets**: Never edit `Discord-Antigravity-MCP/discord-bot/access-policy.toml` or `.env` (enforced by `safety-guard.mjs`). Only edit `*.example.*` templates.
- **Sync after global customization edits**: After editing anything in `Agent-Instructions/` or `actions/`, run `ant .\Agent-Instructions\scripts\sync.mjs` to deploy to `%USERPROFILE%\.gemini\`.
- **Verification commands** (`cargo test`, `cargo clippy`, and `vibetest` are always allowed under Rule 3; only release `.exe` / installer builds remain blocked unless requested):
  - **Universal repo check (recommended)**:
    - Incremental / low-token: `.\utils\vibetest\target\release\vibetest.exe run . --changed --json` (or `cargo run --quiet --manifest-path .\utils\vibetest\Cargo.toml -- run . --changed --json`)
    - Static hygiene only: `.\utils\vibetest\target\release\vibetest.exe hygiene . --json`
    - Full quality gate: `.\utils\vibetest\target\release\vibetest.exe run . --mode full --json`
  - `Agent-Instructions`: `ant .\Agent-Instructions\scripts\sync.mjs --dry-run` + `ant .\Agent-Instructions\tests\hooks_test.mjs` + `ant .\Agent-Instructions\tests\finish_push_test.mjs` + `ant .\Agent-Instructions\tests\installer_test.mjs` (keep `rules/AGENTS.md` under `19,000` bytes warn / `24,000` cap).
  - `Discord-Antigravity-MCP/mcp`: `ant .\Discord-Antigravity-MCP\mcp\test\mcp_test.mjs`
  - `Discord-Antigravity-MCP/discord-bot`: `cargo clippy --all-targets` + `cargo test`
  - `utils/antigravity-launcher`: `cargo clippy --all-targets` + `cargo test` + `cargo check --no-default-features`
  - `utils/czkawka-lite`, `utils/local-bot-control-panel`: `cargo clippy --all-targets` + `cargo test`
  - `utils/vibetest`, `utils/parm`, `utils/et`, `utils/a-sock`, `utils/pwp`, `utils/dung-beetle`, `utils/pheromones`, `utils/meerkat`, `utils/whtmt`: `cargo clippy --all-targets -- -D warnings` + `cargo test`
- **Git hygiene**: Never push to GitHub unless explicitly requested. Keep commit author metadata free of personal emails (`git config user.email "Whomper-Comper@users.noreply.github.com"`).
